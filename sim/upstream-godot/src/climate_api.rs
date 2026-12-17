//! GDScript face of the climate of the game: the class `UpstreamClimate`.
//!
//! A thin adapter over [`crate::climate_game::ClimateGame`] and [`crate::time`], bound to the
//! `UpstreamSim` that holds the game. What the player may see of the future depends on the
//! owned knowledge nodes: the global temperature and CO2 of the past are public; the plume of
//! the global temperature to the horizon needs `climate_downscaling` (feature
//! `multi_decade_plume`); the plume under other emission levels needs `ghg_scenarios`
//! (feature `emission_scenario_sliders`).

use godot::prelude::*;

use crate::{UpstreamSim, climate_game::ClimateGame, game::Game, time};

/// Knowledge node of the multi-decade plume.
const PLUME_NODE: &str = "climate_downscaling";
/// Knowledge node of the emission scenario sliders.
const SCENARIO_NODE: &str = "ghg_scenarios";

#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamClimate {
    sim: Option<Gd<UpstreamSim>>,
    base: Base<RefCounted>,
}

fn floats(v: impl IntoIterator<Item = f64>) -> PackedFloat32Array {
    v.into_iter().map(|x| x as f32).collect()
}

fn g(s: &str) -> GString {
    GString::from(s)
}

impl UpstreamClimate {
    fn with<R>(&self, f: impl FnOnce(&Game, &ClimateGame) -> R) -> Option<R> {
        let sim = self.sim.as_ref()?;
        let sim = sim.bind();
        let game = sim.game.as_ref()?;
        let climate = game.climate.as_ref()?;
        Some(f(game, climate))
    }

    /// Mean regional warming per K of global warming over the year and the units (mean of the
    /// minimum and maximum temperature slopes of the patterns).
    fn regional_factor(climate: &ClimateGame) -> f64 {
        let p = climate.perturbation();
        if p.is_empty() {
            return 1.0;
        }
        let mut sum = 0.0;
        for unit in p {
            for m in 0..12 {
                sum += 0.5 * (unit.pattern.pgw.t_min_per_k[m] + unit.pattern.pgw.t_max_per_k[m]);
            }
        }
        sum / (12.0 * p.len() as f64)
    }
}

#[godot_api]
impl UpstreamClimate {
    /// Binds the class to the `UpstreamSim` that holds the loaded game.
    #[func]
    fn bind(&mut self, sim: Gd<UpstreamSim>) {
        self.sim = Some(sim);
    }

    /// Whether the loaded package has a climate (engine, patterns, generator).
    #[func]
    fn available(&self) -> bool {
        self.with(|_, _| true).unwrap_or(false)
    }

    /// Time of the game: `year` (label year of the next season), `era` (`record` or
    /// `simulated`), `label` (text for the indicator), `record_end`, `horizon`, `can_continue`
    /// (whether weather can be generated after the record).
    #[func]
    fn era(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let _ = self.with(|game, c| {
            let date = game.current_date();
            // No next season: the campaign has reached the horizon, in the simulated weather.
            let era = date.map_or(time::Era::Simulated, |x| time::era(x, c.record_end()));
            d.set(
                "year",
                i64::from(date.map_or_else(|| c.last_year().unwrap_or(0), |x| x.season_year())),
            );
            d.set("era", era.label());
            d.set(
                "simulated",
                era == time::Era::Simulated
                    || date.is_some_and(|x| x.next_season_start() > c.record_end().next_day()),
            );
            d.set("record_end", c.record_end().to_string());
            d.set("horizon", i64::from(time::HORIZON_YEAR));
            d.set("can_continue", c.has_generator());
            // Warming of the weather of the coming season against the record's own climate.
            let year = date.map_or(c.record_end().year, |x| x.season_year());
            d.set(
                "warming_k",
                c.warming_of_generated(year.min(c.last_year().unwrap_or(year)))
                    .unwrap_or(0.0),
            );
        });
        d
    }

    /// The year of the engine most recently run, as a dictionary: `year`, `temperature` (global
    /// mean, K above 1850-1900), `co2`, `erf`, `world_co2_gt`, `baseline_co2_gt`, `player_mt`,
    /// `player_bau_mt`, `multiplier`, `land_mt` (the change by the player's peat soils, included in
    /// `player_mt`), `index` (emissions index against the campaign start),
    /// `weight`, `share`, `effect_k` (effect of the player's and the AI countries' deviations),
    /// `real_effect_k` (effect of the player's emissions at real size), `ai` (array of `name`,
    /// `index`, `target_cut`). Empty without a climate.
    #[func]
    fn status(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let _ = self.with(|game, c| {
            let Some(r) = c.records().last() else { return };
            let year = game.current_date().map_or(r.year, |x| x.season_year());
            d.set("year", i64::from(r.year));
            d.set("temperature", r.temperature_k);
            d.set("co2", r.co2_ppm);
            d.set("erf", r.erf_wm2);
            d.set("world_co2_gt", r.world_co2_gt);
            d.set("baseline_co2_gt", r.baseline_co2_gt);
            d.set("player_mt", r.player_mt);
            d.set("player_bau_mt", r.player_bau_mt);
            d.set("multiplier", c.multiplier());
            d.set("land_mt", r.land_mt);
            d.set("index", c.emissions_index(year));
            d.set("weight", c.weight());
            d.set("share", c.player_share());
            d.set("effect_k", r.effect_k);
            d.set("real_effect_k", r.real_effect_k);
            let ai: VarArray = c
                .ai()
                .iter()
                .map(|a| {
                    let mut e = VarDictionary::new();
                    e.set("name", &g(&a.name));
                    e.set("index", a.index);
                    e.set("target_cut", a.target_cut);
                    e.to_variant()
                })
                .collect();
            d.set("ai", &ai);
        });
        d
    }

    /// The Atlantic overturning circulation in the coming season of a sandbox with a collapse (empty
    /// without one): `year`, `onset_year`, `end_year`, `strength` (final share lost), `lost` (share lost
    /// now), `left_sv`, `present_sv`, `contained` (share of the loss that the warming patterns hold
    /// already), `seasons` (`name`, `temperature_k`, `precipitation` as a share: change beside the
    /// warming), `probability` (how likely it is, in words).
    #[func]
    fn amoc(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let _ = self.with(|game, c| {
            let year = game
                .current_date()
                .map_or_else(|| c.last_year().unwrap_or(0), |x| x.season_year());
            let (Some(s), Some(m)) = (c.amoc_status(year), c.amoc_model()) else {
                return;
            };
            d.set("year", i64::from(year));
            d.set("onset_year", i64::from(s.collapse.onset_year));
            d.set("end_year", i64::from(s.end_year));
            d.set("strength", s.collapse.strength);
            d.set("lost", s.lost);
            d.set("left_sv", s.left_sv);
            d.set("present_sv", s.present_sv);
            d.set("contained", s.contained);
            let seasons: VarArray = s
                .seasons
                .iter()
                .map(|(name, t, p)| {
                    let mut e = VarDictionary::new();
                    e.set("name", *name);
                    e.set("temperature_k", *t);
                    e.set("precipitation", *p);
                    e.to_variant()
                })
                .collect();
            d.set("seasons", &seasons);
            d.set("probability", &g(&m.rules.lever.probability));
        });
        d
    }

    /// Series of every year the engine has run: `years`, `temperature`, `co2`, `player_mt`,
    /// `player_bau_mt`, `world_co2_gt`, `baseline_co2_gt` as arrays.
    #[func]
    fn history(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let _ = self.with(|_, c| {
            let r = c.records();
            d.set("years", &floats(r.iter().map(|x| f64::from(x.year))));
            d.set("temperature", &floats(r.iter().map(|x| x.temperature_k)));
            d.set("co2", &floats(r.iter().map(|x| x.co2_ppm)));
            d.set("player_mt", &floats(r.iter().map(|x| x.player_mt)));
            d.set("player_bau_mt", &floats(r.iter().map(|x| x.player_bau_mt)));
            d.set("world_co2_gt", &floats(r.iter().map(|x| x.world_co2_gt)));
            d.set(
                "baseline_co2_gt",
                &floats(r.iter().map(|x| x.baseline_co2_gt)),
            );
        });
        d
    }

    /// Knowledge level of the climate view: 0 (past only), 1 (plume with the climate sensitivity
    /// range), 2 (plume also for other emission levels).
    #[func]
    fn knowledge_level(&self) -> i64 {
        let Some(sim) = self.sim.as_ref() else {
            return 0;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return 0;
        };
        let k = &game.knowledge;
        if k.owns(SCENARIO_NODE) {
            2
        } else if k.owns(PLUME_NODE) {
            1
        } else {
            0
        }
    }

    /// The temperature plume to the horizon if the player's emissions multiplier were
    /// `multiplier` from next year on (the multiplier of the law in force for a negative value):
    /// `ok`, `level`, `years`, `low`, `central`, `high` (global mean, K above 1850-1900) and
    /// `regional` (mean regional warming per K of global warming). Needs knowledge level 1; other
    /// multipliers than the one in force need level 2.
    #[func]
    fn plume(&self, multiplier: f64) -> VarDictionary {
        let mut d = VarDictionary::new();
        d.set("ok", false);
        let level = self.knowledge_level();
        d.set("level", level);
        if level == 0 {
            d.set(
                "error",
                &g("needs the research node: regional climate downscaling"),
            );
            return d;
        }
        let result = self.with(|_, c| {
            let m = if multiplier < 0.0 || level < 2 {
                c.multiplier()
            } else {
                multiplier
            };
            c.plume(m).map(|p| (p, Self::regional_factor(c)))
        });
        match result {
            Some(Ok((points, regional))) => {
                d.set("ok", true);
                d.set("years", &floats(points.iter().map(|p| f64::from(p.year))));
                d.set("low", &floats(points.iter().map(|p| p.low)));
                d.set("central", &floats(points.iter().map(|p| p.central)));
                d.set("high", &floats(points.iter().map(|p| p.high)));
                d.set("regional", regional);
            }
            Some(Err(e)) => d.set("error", &g(&e)),
            None => d.set("error", &g("no climate")),
        }
        d
    }

    /// Summit state: `open`, `plan` (planned pledge, -1 if none), `summits` (array of `year`,
    /// `pledge` (-1 free rider), `reputation`, `achieved` (-1 until evaluated), `standing_change`
    /// when it was evaluated, `targets`).
    #[func]
    fn summits(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let _ = self.with(|_, c| {
            d.set("open", c.summit_open());
            d.set("plan", c.plan().unwrap_or(-1.0));
            let list: VarArray = c
                .summits()
                .iter()
                .map(|s| {
                    let mut e = VarDictionary::new();
                    e.set("year", i64::from(s.year));
                    e.set("pledge", s.pledge.unwrap_or(-1.0));
                    e.set("reputation", s.reputation);
                    e.set("achieved", s.achieved.unwrap_or(-1.0));
                    if let Some(c) = s.standing_change {
                        e.set("standing_change", c);
                    }
                    e.set("targets", &floats(s.ai_targets.iter().copied()));
                    e.to_variant()
                })
                .collect();
            d.set("summits", &list);
        });
        d
    }

    /// Plans the pledge for the open summit (a cut, 0 to 1); a negative value clears the plan
    /// (staying away). The pledge goes to the society crate when the season ends.
    #[func]
    fn set_pledge(&mut self, cut: f64) {
        if let Some(sim) = self.sim.as_mut()
            && let Some(c) = sim
                .bind_mut()
                .game
                .as_mut()
                .and_then(|g| g.climate.as_mut())
        {
            c.set_pledge((cut >= 0.0).then_some(cut));
        }
    }

    /// Text lines about the climate for the preview ghost, as far as the knowledge allows:
    /// the kind of weather of the preview, the warming it carries and, with the downscaling node,
    /// the regional warming to 2050 and 2100.
    #[func]
    fn preview_lines(&self) -> PackedStringArray {
        let mut lines: Vec<String> = Vec::new();
        let level = self.knowledge_level();
        let _ = self.with(|game, c| {
            let date = game.current_date();
            let end = c.record_end();
            let simulated = date.is_some_and(|x| {
                x.next_season_start().next_season_start().next_season_start() > end.next_day()
            });
            let year = date.map_or(end.year, |x| x.season_year());
            let dt = c
                .warming_of_generated(year.min(c.last_year().unwrap_or(year)))
                .unwrap_or(0.0);
            let regional = Self::regional_factor(c);
            if simulated {
                lines.push(
                    "Weather after the record is simulated; its climate follows the emissions."
                        .to_string(),
                );
            }
            if level >= 1 {
                lines.push(format!(
                    "Warming carried by the weather of the preview: {:+.2} K regional against {}.",
                    dt * regional,
                    end.year
                ));
                if let Ok(p) = c.plume(c.multiplier()) {
                    for target in [2050, 2100] {
                        if let Some(x) = p.iter().find(|x| x.year == target) {
                            let now = c.records().last().map_or(0.0, |r| r.temperature_k);
                            lines.push(format!(
                                "Regional warming from now to {target} at the current emissions: {:+.1} K (range {:+.1} to {:+.1} K).",
                                regional * (x.central - now),
                                regional * (x.low - now),
                                regional * (x.high - now)
                            ));
                        }
                    }
                }
            } else {
                lines.push(
                    "How much the climate will change is unknown without regional climate research."
                        .to_string(),
                );
            }
        });
        lines.iter().map(|l| g(l)).collect()
    }
}
