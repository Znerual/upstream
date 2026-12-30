//! GDScript face of the player actions: the class `UpstreamActions`.
//!
//! A thin adapter over [`crate::actions::Campaign`]; all rules live there. The class works
//! on an `UpstreamSim` (the season loop the HUD already uses): `load` builds the campaign
//! with the water system and installs the resulting game into the `UpstreamSim`, so the
//! HUD, the map layers and the smoke test keep reading from `UpstreamSim` as before.
//! `advance_season` plays the season through the campaign and stores the report in the
//! `UpstreamSim`, so `UpstreamSim.last_season()` stays valid.
//!
//! Actions are described by a kind string and a dictionary: `reservoir` (`unit`,
//! `capacity_mm3`), `wells` (`unit`, `capacity_m3d`), `pipeline` (`from`, `to`,
//! `capacity_m3d`), `treatment` (`unit`, `capacity_m3d`), `station` (`type`, `unit`, -1 for
//! wide-area types). Errors come back as strings or as `{"ok": false, "error": ...}`.

use godot::prelude::*;
use upstream_game::{data::PolicyKind, state::GameStatus};
use upstream_sim::{observe::ensemble::Band, water_use::allocate::Sector};

use crate::{
    UpstreamSim, UpstreamTerrain,
    actions::{Action, Campaign, Message, Preview, SeasonOutcome},
    game::Game,
    water::{TreatmentLevel, sector_name},
};

#[derive(GodotClass)]
#[class(base=RefCounted, init)]
pub(crate) struct UpstreamActions {
    pub(crate) campaign: Option<Campaign>,
    pub(crate) sim: Option<Gd<UpstreamSim>>,
    error: String,
    /// A load running on a worker thread (`start_load`) and the simulation it goes into.
    pub(crate) job: Option<(crate::load_thread::LoadJob, Gd<UpstreamSim>)>,
    /// Mode of the next load (`configure_run`, `modes_api.rs`).
    pub(crate) setup: upstream_game::modes::RunSetup,
    /// Saving and the save the campaign came from (`save_api.rs`).
    pub(crate) saves: crate::save_api::Saves,
    /// The preview of a work with and without it (`trial_api.rs`).
    pub(crate) trials: crate::trial_api::Trials,
    base: Base<RefCounted>,
}

fn g(s: &str) -> GString {
    GString::from(s)
}

fn band_dict(b: &Band) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("p05", b.p05);
    d.set("p25", b.p25);
    d.set("p50", b.p50);
    d.set("p75", b.p75);
    d.set("p95", b.p95);
    d
}

fn bands(v: &[Band]) -> VarArray {
    v.iter().map(|b| band_dict(b).to_variant()).collect()
}

fn preview_dict(p: &Preview) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("ok", true);
    d.set("note", &g(&p.note));
    d.set("width_factor", p.width_factor);
    let seasons: VarArray = p.seasons.iter().map(|s| g(s).to_variant()).collect();
    d.set("seasons", &seasons);
    let series: VarArray = p
        .series
        .iter()
        .map(|s| {
            let mut e = VarDictionary::new();
            e.set("label", &g(&s.label));
            e.set("unit", &g(&s.unit));
            e.set("without", &bands(&s.without));
            e.set("with", &bands(&s.with));
            e.to_variant()
        })
        .collect();
    d.set("series", &series);
    d
}

fn error_dict(message: &str) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("ok", false);
    d.set("error", &g(message));
    d
}

fn messages(m: &[Message]) -> VarArray {
    m.iter()
        .map(|x| {
            let mut d = VarDictionary::new();
            d.set("kind", &g(&x.kind));
            d.set("text", &g(&x.text));
            d.to_variant()
        })
        .collect()
}

fn u(d: &VarDictionary, key: &str, default: i64) -> i64 {
    d.get(key)
        .and_then(|v| {
            v.try_to::<i64>()
                .ok()
                .or_else(|| v.try_to::<f64>().ok().map(|f| f as i64))
        })
        .unwrap_or(default)
}

fn f(d: &VarDictionary, key: &str, default: f64) -> f64 {
    d.get(key)
        .and_then(|v| {
            v.try_to::<f64>()
                .ok()
                .or_else(|| v.try_to::<i64>().ok().map(|i| i as f64))
        })
        .unwrap_or(default)
}

fn unit_arg(d: &VarDictionary, key: &str, units: usize) -> Result<usize, String> {
    let v = u(d, key, -1);
    if v < 0 || v as usize >= units {
        Err(format!("pick a unit on the map ({key})"))
    } else {
        Ok(v as usize)
    }
}

/// Builds an [`Action`] from the kind string and the parameter dictionary.
pub(crate) fn action_of(kind: &str, d: &VarDictionary, units: usize) -> Result<Action, String> {
    Ok(match kind {
        "reservoir" => Action::Reservoir {
            unit: unit_arg(d, "unit", units)?,
            capacity_m3: f(d, "capacity_mm3", 1.0) * 1.0e6,
        },
        "wells" => Action::Wells {
            unit: unit_arg(d, "unit", units)?,
            capacity_m3d: f(d, "capacity_m3d", 1000.0),
        },
        "pipeline" => Action::Pipeline {
            from: unit_arg(d, "from", units)?,
            to: unit_arg(d, "to", units)?,
            capacity_m3d: f(d, "capacity_m3d", 1000.0),
        },
        "treatment" => Action::Treatment {
            unit: unit_arg(d, "unit", units)?,
            capacity_m3d: f(d, "capacity_m3d", 1000.0),
            train: d
                .get("train")
                .and_then(|v| v.try_to::<GString>().ok())
                .map(|s| s.to_string())
                .unwrap_or_default(),
        },
        "wetland" => Action::Wetland {
            unit: unit_arg(d, "unit", units)?,
            share: f(d, "share", 0.0).clamp(0.0, 1.0),
            units: 0.0,
        },
        "wastewater" => Action::Wastewater {
            unit: unit_arg(d, "unit", units)?,
            level: d
                .get("level")
                .and_then(|v| v.try_to::<GString>().ok())
                .map(|s| s.to_string())
                .unwrap_or_default(),
            units: 0.0,
        },
        "land_use" => Action::LandUse {
            unit: unit_arg(d, "unit", units)?,
            targets: ["forest", "wetland", "crop", "built"]
                .iter()
                .filter(|g| d.contains_key(**g))
                .map(|g| ((*g).to_string(), f(d, g, 0.0).clamp(0.0, 1.0)))
                .collect(),
            units: 0.0,
        },
        "flood_protection" => Action::FloodProtection {
            unit: unit_arg(d, "unit", units)?,
            persons: 0.0,
        },
        "floodplain" | "polder" => Action::Floodplain {
            unit: unit_arg(d, "unit", units)?,
            hectares: f(d, "hectares", 0.0),
            polder: kind == "polder",
        },
        "storm_water" => Action::StormWater {
            unit: unit_arg(d, "unit", units)?,
            measure: d
                .get("measure")
                .and_then(|v| v.try_to::<GString>().ok())
                .map_or_else(|| "retention".to_string(), |s| s.to_string()),
            share: f(d, "share", 0.1),
            units: 0.0,
        },
        "soil_care" => Action::SoilCare {
            unit: unit_arg(d, "unit", units)?,
            units: 0.0,
        },
        "buffer_strip" => Action::BufferStrip {
            unit: unit_arg(d, "unit", units)?,
            units: 0.0,
        },
        "hydropower" | "hydropower_upgrade" => Action::Hydropower {
            unit: unit_arg(d, "unit", units)?,
            capacity_mw: f(d, "capacity_mw", 20.0),
            upgrade: kind == "hydropower_upgrade",
        },
        "infiltration_basin" | "injection_well" | "bank_filtration" => Action::Recharge {
            unit: unit_arg(d, "unit", units)?,
            kind: crate::actions::recharge::RechargeKind::parse(kind)
                .ok_or_else(|| format!("unknown recharge kind {kind}"))?,
            capacity_m3d: f(d, "capacity_m3d", 1000.0),
        },
        "desalination" => Action::Desalination {
            unit: unit_arg(d, "unit", units)?,
            capacity_m3d: f(d, "capacity_m3d", 5000.0),
        },
        "fish_pass" => Action::FishPass {
            unit: unit_arg(d, "unit", units)?,
            barriers: 0.0,
        },
        "river_restoration" => Action::RiverRestoration {
            unit: unit_arg(d, "unit", units)?,
            km: f(d, "km", 0.0),
            units: 0.0,
        },
        "hazard_protection" => Action::HazardProtection {
            unit: unit_arg(d, "unit", units)?,
        },
        "emergency_power" => Action::EmergencyPower {
            unit: unit_arg(d, "unit", units)?,
            persons: 0.0,
        },
        "elevated_storage" => Action::ElevatedStorage {
            unit: unit_arg(d, "unit", units)?,
            capacity_m3: f(d, "capacity_m3", 1000.0),
        },
        "wind_park" | "solar_park" => Action::PowerPark {
            unit: unit_arg(d, "unit", units)?,
            kind: crate::power_parks::ParkKind::parse(kind)
                .ok_or_else(|| format!("unknown park kind {kind}"))?,
            capacity_mw: f(d, "capacity_mw", 20.0),
        },
        "pumped_storage" => Action::PumpedStorage {
            unit: unit_arg(d, "unit", units)?,
            capacity_mw: f(d, "capacity_mw", 200.0),
        },
        "station" => {
            let unit = u(d, "unit", -1);
            Action::Station {
                type_id: d
                    .get("type")
                    .and_then(|v| v.try_to::<GString>().ok())
                    .map(|s| s.to_string())
                    .unwrap_or_default(),
                unit: (unit >= 0).then_some(unit as usize),
            }
        }
        other => return Err(format!("unknown action kind {other}")),
    })
}

fn level_name(l: TreatmentLevel) -> &'static str {
    l.name()
}

/// The load of `UpstreamActions.load` and `start_load`.
fn load_spec(
    dir: GString,
    regions_dir: GString,
    region: GString,
    seed: i64,
    demand_stress: f64,
    run: upstream_game::modes::RunSetup,
) -> crate::load_thread::LoadSpec {
    crate::load_thread::LoadSpec {
        dir: dir.to_string().into(),
        campaign: Some(crate::load_thread::CampaignSpec {
            regions_dir: regions_dir.to_string().into(),
            region: region.to_string(),
            seed: seed.max(0) as u64,
            demand_stress,
            run,
        }),
        regions_dir: None,
        save: None,
    }
}

impl UpstreamActions {
    /// Installs a loaded campaign and its game into `sim`.
    fn install(
        &mut self,
        sim: Gd<UpstreamSim>,
        result: Result<crate::load_thread::Loaded, String>,
    ) -> GString {
        match result {
            Ok(loaded) => {
                let Some(campaign) = loaded.campaign else {
                    return g("the load has no campaign");
                };
                self.trials.stop();
                let mut s = sim.clone();
                {
                    let mut b = s.bind_mut();
                    b.params_source = loaded.params_source;
                    b.views = Some(loaded.views);
                    b.game = Some(loaded.game);
                    // The season of the report windows: the last one of a saved campaign.
                    b.last = campaign.last().map(|o| o.report.clone());
                }
                self.sim = Some(sim);
                self.campaign = Some(campaign);
                self.saves.loaded(loaded.origin, loaded.saved);
                GString::new()
            }
            Err(e) => g(&e),
        }
    }

    /// Runs `body` with the campaign and the game of the connected `UpstreamSim`.
    pub(crate) fn with<R>(
        &mut self,
        body: impl FnOnce(&mut Campaign, &mut Game) -> R,
    ) -> Option<R> {
        let campaign = self.campaign.as_mut()?;
        let mut sim = self.sim.clone()?;
        let mut sim = sim.bind_mut();
        let game = sim.game.as_mut()?;
        Some(body(campaign, game))
    }

    fn outcome_dict(&self, out: &SeasonOutcome, campaign: &Campaign) -> VarDictionary {
        let mut d = VarDictionary::new();
        d.set("year", i64::from(out.year));
        d.set("season", &g(out.season.name()));
        d.set("code", &g(out.season.code()));
        d.set("reliability", out.supply.reliability());
        d.set("requested_m3", out.supply.requested_m3());
        d.set("delivered_m3", out.supply.delivered_m3());
        d.set("safe_share", out.safe_share);
        let sectors: VarArray = out
            .supply
            .sectors
            .iter()
            .map(|s| {
                let mut e = VarDictionary::new();
                e.set("name", &g(sector_name(s.sector)));
                e.set("requested_m3", s.requested_m3);
                e.set("delivered_m3", s.delivered_m3);
                e.set("reliability", s.reliability());
                let reasons: VarArray = s
                    .reasons
                    .iter()
                    .take(4)
                    .map(|r| {
                        let mut x = VarDictionary::new();
                        x.set("text", &g(&r.text));
                        x.set("m3", r.shortage_m3);
                        x.to_variant()
                    })
                    .collect();
                e.set("reasons", &reasons);
                e.to_variant()
            })
            .collect();
        d.set("sectors", &sectors);
        // Industry and power stations with their own water: `name`, `requested_m3`, `delivered_m3`, `river_m3`, `wells_m3`;
        // `link` is the factor on the volume if it followed output or generation (0 before the economic model acts), `linked`
        // whether the game uses it.
        let linked = upstream_game::economy2::works_linked(campaign.config(), campaign.state());
        let shadow = (campaign.state().economy2.as_ref())
            .filter(|s| s.active)
            .map(|s| s.works_shadow);
        let works: VarArray = [Sector::Industry, Sector::Energy]
            .into_iter()
            .filter_map(|sector| {
                let own = (out.works.iter())
                    .filter(|w| w.sector == sector && campaign.ownership().is_own(w.unit));
                let sum = own.fold([0.0; 4], |s, w| {
                    let v = [w.requested_m3, w.delivered_m3, w.river_m3, w.wells_m3];
                    std::array::from_fn(|k| s[k] + v[k])
                });
                (sum[0] > 0.0).then(|| {
                    let k = crate::works_water::index(sector);
                    let mut e = VarDictionary::new();
                    e.set("name", &g(["Industrial works", "Power stations"][k]));
                    for (key, v) in ["requested_m3", "delivered_m3", "river_m3", "wells_m3"]
                        .into_iter()
                        .zip(sum)
                    {
                        e.set(key, v);
                    }
                    e.set("link", shadow.map_or(0.0, |s| s[k]));
                    e.set("linked", linked[k]);
                    e.to_variant()
                })
            })
            .collect();
        d.set("works", &works);
        // The player's units; foreign units are simulated, not governed (`neighbour_shares`).
        let owners = campaign.ownership();
        let units: VarArray = out
            .supply
            .units
            .iter()
            .filter(|s| owners.is_own(s.unit))
            .map(|s| {
                let mut e = VarDictionary::new();
                e.set("unit", s.unit as i64);
                e.set("requested_m3", s.requested_m3);
                e.set("reliability", s.reliability());
                e.set("why", &g(&s.why));
                e.set("treatment", &g(level_name(out.treatment[s.unit])));
                e.to_variant()
            })
            .collect();
        d.set("units", &units);
        let c = &out.capital;
        let mut cap = VarDictionary::new();
        cap.set("unit", c.unit as i64);
        cap.set("population", c.population);
        cap.set("requested_m3", c.requested_m3);
        cap.set("delivered_m3", c.delivered_m3);
        cap.set("reserve_m3", c.reserve_m3);
        cap.set("reserve_prev_m3", c.reserve_prev_m3);
        cap.set("trend_days", c.trend_days.unwrap_or(-1.0));
        cap.set("crate_days", c.crate_days.unwrap_or(-1.0));
        cap.set(
            "countdown_days",
            c.countdown_days(campaign.params().day_zero.show_below_days)
                .unwrap_or(-1.0),
        );
        d.set("capital", &cap);
        d.set("messages", &messages(&out.messages));
        let b = &out.turn.budget;
        let mut bd = VarDictionary::new();
        bd.set("tax", b.tax_revenue);
        bd.set("tariff", b.tariff_revenue);
        bd.set("network_opex", b.network_opex);
        bd.set("works_opex", b.works_opex);
        bd.set("grants", b.grants);
        bd.set("outbreak_response", b.outbreak_response);
        bd.set("administration", b.administration);
        bd.set("research_staff", b.research_staff);
        bd.set("flood_repair", b.flood_repair);
        bd.set("drought_response", b.drought_response);
        bd.set("mandatory", b.mandatory());
        bd.set("project_opex", b.project_opex);
        bd.set("maintenance", b.maintenance);
        bd.set("construction", b.construction);
        bd.set("enforcement", b.enforcement);
        bd.set("research", b.research);
        bd.set("admin", b.admin);
        bd.set("interest", b.interest);
        bd.set("electricity_sales", b.electricity_sales);
        bd.set("renewables_programme", b.renewables_programme);
        bd.set("food_programmes", b.food_programmes);
        bd.set("hazard_repair", b.hazard_repair);
        bd.set("disaster_fund", b.disaster_fund);
        bd.set("network_energy", b.network_energy);
        bd.set("debt_before", b.debt_before);
        bd.set("debt_after", b.debt_after);
        d.set("budget", &bd);
        let w = &out.turn.why;
        let mut why = VarDictionary::new();
        why.set("before", w.mean_before);
        why.set("after", w.mean_after);
        let causes: VarArray = w
            .country
            .iter()
            .take(8)
            .map(|c| {
                let mut x = VarDictionary::new();
                x.set("cause", &g(&cause_text(&c.cause, campaign.config())));
                x.set("points", c.points);
                x.set("event", is_world_event(&c.cause, campaign.config()));
                x.to_variant()
            })
            .collect();
        why.set("causes", &causes);
        d.set("why", &why);
        d
    }
}

/// Whether a cause of the approval is a historic world event, whose points are an estimate.
fn is_world_event(c: &upstream_game::groups::Cause, cfg: &upstream_game::Config) -> bool {
    let upstream_game::groups::Cause::Event(label) = c else {
        return false;
    };
    cfg.world_events.events.iter().any(|e| &e.label == label)
}

pub(crate) fn cause_text(c: &upstream_game::groups::Cause, cfg: &upstream_game::Config) -> String {
    use upstream_game::data::Driver;
    use upstream_game::groups::Cause;
    match c {
        Cause::Driver(dr) => match dr {
            Driver::ShortageHousehold => "household shortage",
            Driver::ShortageRural => "rural shortage",
            Driver::ShortageFarm => "farm shortage",
            Driver::ShortageIndustry => "industry shortage",
            Driver::Health => "health",
            Driver::Ecology => "river ecology",
            Driver::Prosperity => "economy",
            Driver::Debt => "debt",
            Driver::Condition => "state of the infrastructure",
            Driver::EnergyPrice => "electricity price",
            Driver::RiverStress => "rivers below hydropower plants",
            Driver::HydroLoss => "hydropower lost to the laws",
            Driver::ImportShare => "electricity imports",
            Driver::FoodPrice => "food prices",
            Driver::FarmIncome => "farm income",
        }
        .to_string(),
        Cause::Policy(id) => format!(
            "law: {}",
            cfg.policy(id)
                .map_or(id.as_str(), |p| p.name.as_str())
                .to_lowercase()
        ),
        Cause::Event(e) => e.clone(),
        Cause::Reversion => "drift back to the baseline".to_string(),
        Cause::Clamp => "limit of the scale".to_string(),
    }
}

#[godot_api]
impl UpstreamActions {
    /// Builds the campaign for the package in `dir` and installs its game into `sim`.
    /// `regions_dir` holds `common/` and `<region>/`. Returns an error message or "".
    #[func]
    fn load(
        &mut self,
        sim: Gd<UpstreamSim>,
        dir: GString,
        regions_dir: GString,
        region: GString,
        seed: i64,
        demand_stress: f64,
    ) -> GString {
        let spec = load_spec(
            dir,
            regions_dir,
            region,
            seed,
            demand_stress,
            self.setup.clone(),
        );
        let result = crate::load_thread::load(&spec, &crate::load_progress::Progress::none());
        self.install(sim, result)
    }

    /// Starts loading as `load` on a worker thread; poll `load_progress()` every frame and call
    /// `finish_load()` once it reports `finished`. Returns "" or why the thread could not start.
    #[func]
    fn start_load(
        &mut self,
        sim: Gd<UpstreamSim>,
        dir: GString,
        regions_dir: GString,
        region: GString,
        seed: i64,
        demand_stress: f64,
    ) -> GString {
        let spec = load_spec(
            dir,
            regions_dir,
            region,
            seed,
            demand_stress,
            self.setup.clone(),
        );
        match crate::load_thread::LoadJob::start(spec) {
            Ok(job) => {
                self.job = Some((job, sim));
                GString::new()
            }
            Err(e) => g(&e),
        }
    }

    /// Progress of the load started with `start_load`: stage, label, detail, fraction, elapsed
    /// seconds, finished, seconds per finished stage (`progress_dict` in `lib.rs`).
    #[func]
    fn load_progress(&self) -> VarDictionary {
        match &self.job {
            Some((job, _)) => crate::progress_dict(job.snapshot(), job.is_finished()),
            None => crate::progress_dict(None, true),
        }
    }

    /// Waits for the load of `start_load` and installs it; returns "" or the error.
    #[func]
    fn finish_load(&mut self) -> GString {
        match self.job.take() {
            Some((job, sim)) => {
                let result = job.join();
                self.install(sim, result)
            }
            None => g("no load was started"),
        }
    }

    #[func]
    fn is_loaded(&self) -> bool {
        self.campaign.is_some()
    }

    /// Plays one season with the queued decisions. False if the game is over or the data end;
    /// `last_error()` says why.
    #[func]
    fn advance_season(&mut self) -> bool {
        // The season has the processor for itself, and what a preview still computes is about a state that is gone.
        self.trials.stop();
        let Some(result) = self.with(|c, game| c.advance(game).map(|o| o.report.clone())) else {
            self.error = "not loaded".into();
            return false;
        };
        match result {
            Ok(report) => {
                if let Some(sim) = self.sim.as_mut() {
                    sim.bind_mut().last = Some(report);
                }
                self.error.clear();
                true
            }
            Err(e) => {
                self.error = e;
                false
            }
        }
    }

    #[func]
    fn last_error(&self) -> GString {
        g(&self.error)
    }

    /// "running", "completed" (the run reached its end year), or why the game was lost.
    #[func]
    fn status(&self) -> GString {
        match self.campaign.as_ref().map(|c| c.state().status) {
            Some(GameStatus::Lost(r)) => g(&format!("lost: {r:?}")),
            Some(GameStatus::Completed) => g("completed"),
            _ => g("running"),
        }
    }

    /// Everything of the last season for the panels; empty before the first season.
    #[func]
    fn outcome(&self) -> VarDictionary {
        match self.campaign.as_ref() {
            Some(c) => c
                .last()
                .map(|o| self.outcome_dict(o, c))
                .unwrap_or_default(),
            None => VarDictionary::new(),
        }
    }

    /// Delivered share of the demand of each unit in the last season (1 before the first).
    #[func]
    fn unit_reliability(&self) -> PackedFloat32Array {
        let Some(c) = self.campaign.as_ref() else {
            return PackedFloat32Array::new();
        };
        let mut v = vec![1.0f32; c.units()];
        if let Some(o) = c.last() {
            for s in &o.supply.units {
                v[s.unit] = s.reliability() as f32;
            }
        }
        v.into_iter().collect()
    }

    /// Maintenance level of the infrastructure (0 to 1), set when the season ends.
    #[func]
    fn plan_maintenance(&mut self, level: f64) {
        if let Some(c) = self.campaign.as_mut() {
            c.plan_maintenance_level(level);
        }
    }

    /// Sandbox lever, see `Campaign::set_demand_stress`.
    #[func]
    fn set_demand_stress(&mut self, factor: f64) {
        if let Some(c) = self.campaign.as_mut() {
            c.set_demand_stress(factor);
        }
    }

    /// Treasury and politics.
    #[func]
    fn treasury(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        let s = c.state();
        d.set("season_index", i64::from(s.season));
        d.set("debt_meur", s.debt_meur);
        d.set("political_capital", s.political_capital);
        d.set("maintenance_level", c.maintenance_level());
        d.set("credibility", s.credibility);
        // Government or opposition (`upstream_game::opposition`), and the year of the next
        // election (held before its spring; 0: none before the end of the run).
        d.set("in_opposition", s.in_opposition());
        d.set("role", crate::politics_api::role_id(s));
        d.set("administers", c.in_office());
        d.set("offers", s.politics.offers.len() as i64);
        d.set(
            "next_election_year",
            i64::from(c.next_election_year().unwrap_or(0)),
        );
        d.set("approval", s.mean_approval(c.config()));
        d.set("gdp_meur_year", s.gdp_meur_year);
        // Only a game with the economic model has it (`economy2_api.rs`).
        if let Some(e) = c.last().and_then(|o| o.turn.economy2.as_ref()) {
            d.set("economy", &crate::economy2_api::report(c, e));
        }
        d.set(
            "gdp_per_head_eur",
            if s.population > 0.0 {
                s.gdp_meur_year * 1.0e6 / s.population
            } else {
                0.0
            },
        );
        d.set("population_factor", s.economy.population_factor);
        d.set("public_capital_factor", s.economy.public_capital_factor);
        d.set("water_capital_meur", s.economy.water_capital_meur);
        d.set("stations", c.station_count(game) as i64);
        d.set("law", &g(&c.law_text()));
        d.set("stress", c.demand_stress());
        d.set("scale", c.scale(c.start_demand()));
        d.set("capital_unit", c.capital_unit() as i64);
        // Grants to municipalities: rate in force, statutory rate, pace of the connection
        // programme and the commitments still to pay.
        d.set(
            "grant_rate",
            upstream_game::mandatory::grant_rate(c.config(), s),
        );
        d.set(
            "grant_statutory",
            upstream_game::mandatory::statutory_rate(c.config(), s.year()),
        );
        d.set(
            "grant_pace",
            upstream_game::mandatory::connection_pace(c.config(), s),
        );
        d.set("grant_lead_years", s.grants.lead_years);
        d.set("grants_outstanding_meur", s.grants.outstanding_meur());
        // Municipal waterworks: capacity added since the start, m3/day at country
        // scale, and the investment per m3/day that the grants refer to.
        d.set("works_added_total_m3d", s.grants.works_added_total_m3d);
        d.set(
            "works_opex_eur_per_m3d_year",
            c.config().rules.network.works_eur_per_m3d_year,
        );
        d.set(
            "works_eur_per_m3d",
            c.config().rules.grants.works_eur_per_m3d,
        );
        let groups: VarArray = s
            .groups
            .iter()
            .map(|gr| {
                let mut e = VarDictionary::new();
                e.set("id", &g(&gr.id));
                e.set(
                    "name",
                    &g(c.config().group(&gr.id).map_or(&gr.id, |x| &x.name)),
                );
                e.set("approval", gr.approval);
                e.to_variant()
            })
            .collect();
        d.set("groups", &groups);
        d
    }

    // ----- build actions ------------------------------------------------------------------

    /// Cost, time and validity of an action. `{"ok": true, capex_meur, build_seasons,
    /// running_meur_year, length_km, effect, warnings}`, after the record with the economic model also
    /// `price` (`base_meur` at the prices of 2020, `building` and `running` in percent against them,
    /// `page` of the explanation), or `{"ok": false, "error"}`.
    #[func]
    fn quote(&mut self, kind: GString, params: VarDictionary) -> VarDictionary {
        let kind = kind.to_string();
        self.with(|c, game| {
            let action = action_of(&kind, &params, c.units())?;
            c.quote(game, &action)
        })
        .map_or_else(
            || error_dict("not loaded"),
            |r| match r {
                Ok(q) => {
                    let mut d = VarDictionary::new();
                    d.set("ok", true);
                    d.set("capex_meur", q.capex_meur);
                    d.set("build_seasons", i64::from(q.build_seasons));
                    d.set("running_meur_year", q.running_meur_year);
                    d.set("length_km", q.length_km);
                    d.set("effect", &g(&q.effect));
                    let w: VarArray = q.warnings.iter().map(|x| g(x).to_variant()).collect();
                    d.set("warnings", &w);
                    if let Some(p) = &q.price {
                        let mut x = VarDictionary::new();
                        x.set("base_meur", p.base_meur);
                        x.set("building", 100.0 * (p.building - 1.0));
                        x.set("running", 100.0 * (p.running - 1.0));
                        x.set("page", &g(&p.page));
                        d.set("price", &x);
                    }
                    d
                }
                Err(e) => error_dict(&e),
            },
        )
    }

    /// Queues an action for the end of the season. Returns an error message or "".
    #[func]
    fn plan(&mut self, kind: GString, params: VarDictionary) -> GString {
        let kind = kind.to_string();
        let expected = self.expected(&kind, &params);
        let r = self.with(|c, game| {
            let action = action_of(&kind, &params, c.units())?;
            c.plan(game, action.clone())?;
            // What the preview of this very work expected, for the debrief.
            if let Some(p) = expected {
                c.expect(&action, p);
            }
            Ok::<(), String>(())
        });
        match r {
            Some(Ok(())) => GString::new(),
            Some(Err(e)) => g(&e),
            None => g("not loaded"),
        }
    }

    #[func]
    fn unplan(&mut self, index: i64) -> bool {
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan(index.max(0) as usize))
    }

    /// Preview ghost of an action: bands with and without it.
    #[func]
    fn preview(&mut self, kind: GString, params: VarDictionary) -> VarDictionary {
        let kind = kind.to_string();
        self.with(|c, game| {
            let action = action_of(&kind, &params, c.units())?;
            c.preview(game, &action)
        })
        .map_or_else(
            || error_dict("not loaded"),
            |r| r.map_or_else(|e| error_dict(&e), |p| preview_dict(&p)),
        )
    }

    /// Queued orders, projects under construction and working projects.
    #[func]
    fn projects(&self) -> VarArray {
        let Some(c) = self.campaign.as_ref() else {
            return VarArray::new();
        };
        let companies =
            upstream_game::economy2::model(c.config()).zip(c.state().economy2.as_deref());
        c.projects()
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mut d = VarDictionary::new();
                d.set("index", i as i64);
                d.set("uid", i64::from(p.uid));
                d.set("label", &g(&p.label));
                d.set("kind", p.kind);
                d.set("planned", p.planned);
                d.set("leaving", p.leaving);
                d.set("building", p.building);
                d.set("seasons_left", i64::from(p.seasons_left));
                d.set("condition", p.condition);
                d.set("capex_meur", p.capex_meur);
                // Only a game with the economic model names a company, and only while it builds.
                if p.building
                    && !p.planned
                    && let Some((name, _)) = companies.and_then(|(m, s)| m.builder(s, p.uid))
                {
                    d.set("builder", &g(&name));
                }
                d.to_variant()
            })
            .collect()
    }

    /// Planned orders only, in the order of `unplan`.
    #[func]
    fn planned_count(&self) -> i64 {
        self.campaign
            .as_ref()
            .map_or(0, |c| c.planned().len() as i64)
    }

    /// Markers for the map: `{unit, kind, building}` of projects with a site.
    #[func]
    fn markers(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return VarArray::new();
        };
        let mut out: VarArray = c
            .markers()
            .into_iter()
            .map(|(unit, kind, building)| {
                let mut d = VarDictionary::new();
                d.set("unit", unit as i64);
                d.set("kind", &g(&kind));
                d.set("building", building);
                d.to_variant()
            })
            .collect();
        for s in game.knowledge.network.open() {
            if let upstream_sim::observe::stations::Location::Unit(unit) = s.location {
                let mut d = VarDictionary::new();
                d.set("unit", unit as i64);
                d.set("kind", &g("station"));
                d.set("building", false);
                d.set("type", &g(&s.type_id));
                out.push(&d.to_variant());
            }
        }
        out
    }

    /// Pipelines that work, `{from, to}`.
    #[func]
    fn pipelines(&self) -> VarArray {
        let Some(c) = self.campaign.as_ref() else {
            return VarArray::new();
        };
        c.infrastructure()
            .pipelines
            .iter()
            .map(|p| {
                let mut d = VarDictionary::new();
                d.set("from", p.from as i64);
                d.set("to", p.to as i64);
                d.to_variant()
            })
            .collect()
    }

    /// Reservoirs that exist, `{unit, area_m2, storage_m3, capacity_m3}`.
    #[func]
    fn lakes(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return VarArray::new();
        };
        let _ = c;
        game.basin()
            .river
            .waterbodies
            .iter()
            .enumerate()
            .filter_map(|(unit, b)| {
                let upstream_sim::lakes::Waterbody::Reservoir(r) = b.as_ref()? else {
                    return None;
                };
                let mut d = VarDictionary::new();
                d.set("unit", unit as i64);
                d.set("area_m2", r.area_m2());
                d.set("storage_m3", r.storage_m3);
                d.set("capacity_m3", r.capacity_m3());
                Some(d.to_variant())
            })
            .collect()
    }

    /// Stations of the network, `{id, type, unit}` (unit -1 for wide-area stations).
    #[func]
    fn stations(&self) -> VarArray {
        let (Some(_c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return VarArray::new();
        };
        game.knowledge
            .network
            .stations
            .iter()
            .map(|s| {
                let mut d = VarDictionary::new();
                d.set("id", s.id as i64);
                d.set("type", &g(&s.type_id));
                d.set(
                    "unit",
                    match s.location {
                        upstream_sim::observe::stations::Location::Unit(u) => u as i64,
                        upstream_sim::observe::stations::Location::Basin => -1,
                    },
                );
                d.set("failed", s.failed);
                d.to_variant()
            })
            .collect()
    }

    /// Whether the region has an aquifer model that managed recharge can fill.
    #[func]
    fn recharge_available(&self) -> bool {
        let Some(sim) = self.sim.as_ref() else {
            return false;
        };
        let sim = sim.bind();
        sim.game
            .as_ref()
            .is_some_and(|g| g.basin().aquifer.is_some())
    }

    /// Station types that can be built now: `{id, name, cost_meur, per_unit}`.
    #[func]
    fn buildable_stations(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return VarArray::new();
        };
        c.buildable_stations(game)
            .into_iter()
            .map(|(id, name, cost, per_unit)| {
                let mut d = VarDictionary::new();
                d.set("id", &g(&id));
                d.set("name", &g(&name));
                d.set("cost_meur", cost);
                d.set("per_unit", per_unit);
                d.to_variant()
            })
            .collect()
    }

    /// Facts about one unit for the hover text.
    #[func]
    fn unit_info(&self, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        if unit < 0 || unit as usize >= c.units() {
            return d;
        }
        let u = unit as usize;
        let rows = c.demand_now(game);
        let infra = c.infrastructure();
        d.set("unit", unit);
        d.set("population", rows[u].population);
        d.set("demand_m3d", rows[u].total());
        d.set("area_km2", game.package().reaches[u].area_km2);
        d.set("mean_flow_m3s", c.mean_outflow_m3s(u));
        d.set("wells_m3d", infra.wells_m3d[u]);
        d.set("treatment", &g(c.treatment_levels(&rows)[u].name()));
        d.set("capital", u == c.capital_unit());
        let owners = c.ownership();
        d.set("foreign", !owners.is_own(u));
        d.set("owner", &g(owners.owner_name(u).unwrap_or("")));
        d.set("owner_id", &g(owners.neighbour(u).unwrap_or("")));
        d.set("country", &g(owners.country_code(u)));
        d.set(
            "reliability",
            c.last()
                .and_then(|o| o.supply.unit(u).map(|s| s.reliability()))
                .unwrap_or(1.0),
        );
        // Floodplains, storm water and soil (flood_land.rs).
        let works = c.works(None);
        let w = &works[u];
        d.set(
            "floodplain_potential_ha",
            c.floodplain_potential_ha(game, u).unwrap_or(0.0),
        );
        d.set("floodplain_ha", w.floodplain_ha);
        d.set("polder_ha", w.polder_ha);
        let basin = game.basin();
        let stored: f64 = [basin.river.floodplain(u), basin.river.polder(u)]
            .iter()
            .flatten()
            .map(|f| f.storage_m3)
            .sum();
        d.set("floodplain_storage_m3", stored);
        d.set("sealed_ha", c.sealed_ha(game, u));
        d.set("storm_retention", w.retention);
        d.set("storm_unsealing", w.unsealing);
        d.set("storm_separation", w.separation);
        d.set("farmland_ha", c.farmland_ha(game, u));
        d.set("soil_care", w.soil_care);
        d.set("buffer_strip", w.buffer);
        d.set("strip_ha", c.strip_ha(game, u));
        let (restored, restorable) = c.restoration_km(u);
        d.set("restored_km", restored);
        d.set("restorable_km", restorable);
        let levers = c.levers_of(u).copied().unwrap_or_default();
        d.set("drained_share", levers.drained);
        d.set("peat_t_co2e", levers.peat_t_co2e);
        d.set("layered_soil", basin.has_layered_soil(u));
        d.set(
            "compaction",
            c.field_compaction().get(u).copied().unwrap_or(-1.0),
        );
        d.set("soil_text", &g(&c.soil_text(game, u)));
        d
    }

    /// Owner of every unit: the display name of the neighbour (`regions/<region>/society.toml`)
    /// for a foreign unit, "" for the player's own units. Foreign units are simulated, not
    /// governed (`ownership.rs`).
    #[func]
    fn unit_owners(&self) -> PackedStringArray {
        self.campaign
            .as_ref()
            .map_or_else(PackedStringArray::new, |c| {
                let o = c.ownership();
                (0..o.units())
                    .map(|u| GString::from(o.owner_name(u).unwrap_or("")))
                    .collect()
            })
    }

    /// Units, area (km2), people and water demand (m3/day) per neighbour that owns units of the
    /// map, `{id, name, units, area_km2, population, demand_m3d}`, at the date of the game.
    #[func]
    fn neighbour_shares(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return VarArray::new();
        };
        c.neighbour_shares(game)
            .iter()
            .map(|s| {
                let mut d = VarDictionary::new();
                d.set("id", &g(&s.id));
                d.set("name", &g(&s.name));
                d.set("units", s.units as i64);
                d.set("area_km2", s.area_km2);
                d.set("population", s.population);
                d.set("demand_m3d", s.demand_m3d);
                d.to_variant()
            })
            .collect()
    }

    /// World position (x, y, z) of the dam site of every unit: the lowest cell of the unit,
    /// lifted by `lift` above the terrain.
    #[func]
    fn unit_anchors(&self, terrain: Gd<UpstreamTerrain>, lift: f64) -> PackedVector3Array {
        let t = terrain.bind();
        let Some(t) = t.terrain.as_ref() else {
            return PackedVector3Array::new();
        };
        let units = self.campaign.as_ref().map_or(0, Campaign::units);
        let mut best: Vec<Option<(f32, usize)>> = vec![None; units];
        for (i, (&u, &e)) in t.unit.iter().zip(&t.elevation).enumerate() {
            if let Some(slot) = best.get_mut(usize::from(u))
                && slot.is_none_or(|(be, _)| e < be)
            {
                *slot = Some((e, i));
            }
        }
        best.into_iter()
            .map(|b| match b {
                Some((_, i)) => {
                    let (x, z) = ((i % t.width) as f32 + 0.5, (i / t.width) as f32 + 0.5);
                    Vector3::new(x, t.height_at(x, z) + lift as f32, z)
                }
                None => Vector3::ZERO,
            })
            .collect()
    }

    /// Picks the unit under a ray (from `Camera3D.project_ray_origin/normal`): `{unit,
    /// position}`, unit -1 when the ray misses the catchment.
    #[func]
    fn pick_unit(
        &self,
        terrain: Gd<UpstreamTerrain>,
        origin: Vector3,
        direction: Vector3,
    ) -> VarDictionary {
        let mut d = VarDictionary::new();
        d.set("unit", -1_i64);
        let t = terrain.bind();
        let Some(t) = t.terrain.as_ref() else {
            return d;
        };
        let dir = direction.normalized();
        // A wide view has its camera far back: start above the highest ground.
        let start = ((origin.y - 80.0) / (-dir.y).max(0.01)).max(0.0);
        let mut prev = start;
        let mut hit = None;
        let mut s = start;
        while s < start + 900.0 {
            let p = origin + dir * s;
            let inside = p.x >= 0.0 && p.z >= 0.0 && p.x < t.width as f32 && p.z < t.height as f32;
            if inside && p.y <= t.height_at(p.x, p.z) {
                let (mut lo, mut hi) = (prev, s);
                for _ in 0..12 {
                    let mid = 0.5 * (lo + hi);
                    let q = origin + dir * mid;
                    if q.y <= t.height_at(q.x, q.z) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                hit = Some(origin + dir * hi);
                break;
            }
            prev = s;
            s += 0.5;
        }
        if let Some(p) = hit {
            let (i, j) = (p.x.floor() as isize, p.z.floor() as isize);
            let cell = if i >= 0 && j >= 0 && (i as usize) < t.width && (j as usize) < t.height {
                t.unit[j as usize * t.width + i as usize]
            } else {
                crate::package::NO_UNIT
            };
            // Only cells inside the catchment count (no snapping to far cells).
            if cell != crate::package::NO_UNIT {
                d.set("unit", i64::from(cell));
            }
            d.set("position", p);
        }
        d
    }

    // ----- research -----------------------------------------------------------------------

    #[func]
    fn research_list(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return VarArray::new();
        };
        c.research_list(game)
            .iter()
            .map(|e| {
                let mut d = VarDictionary::new();
                d.set("id", &g(&e.id));
                d.set("name", &g(&e.name));
                d.set("tier", i64::from(e.tier));
                d.set("cost_meur", e.cost_meur);
                d.set("build_seasons", i64::from(e.build_seasons));
                d.set("earliest_year", i64::from(e.earliest_year));
                d.set("owned", e.owned);
                d.set("in_progress", e.in_progress);
                d.set("seasons_left", i64::from(e.seasons_left));
                d.set("planned", e.planned);
                d.set("blocked", &g(&e.blocked));
                d.set("running_meur_year", e.running_meur_year);
                d.to_variant()
            })
            .collect()
    }

    #[func]
    fn plan_research(&mut self, id: GString) -> GString {
        let id = id.to_string();
        match self.with(|c, game| c.plan_research(game, &id)) {
            Some(Ok(())) => GString::new(),
            Some(Err(e)) => g(&e),
            None => g("not loaded"),
        }
    }

    #[func]
    fn unplan_research(&mut self, id: GString) -> bool {
        let id = id.to_string();
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan_research(&id))
    }

    // ----- laws ---------------------------------------------------------------------------

    /// Policies of the society crate for the law panel.
    #[func]
    fn policies(&self) -> VarArray {
        let Some(c) = self.campaign.as_ref() else {
            return VarArray::new();
        };
        c.policy_views()
            .iter()
            .map(|p| {
                let mut d = VarDictionary::new();
                d.set("id", &g(&p.id));
                d.set("name", &g(&p.name));
                d.set("kind", &g(&format!("{:?}", p.kind)));
                d.set("min", p.min);
                d.set("max", p.max);
                d.set("default", p.default);
                // Step of the slider: a price in whole tens.
                d.set(
                    "step",
                    match p.kind {
                        PolicyKind::NationalTicket | PolicyKind::StateTicket => 10.0,
                        _ => (p.max - p.min) / 40.0,
                    },
                );
                d.set("level", p.level);
                d.set("choice", &g(&p.choice));
                let choices: VarArray = p
                    .choices
                    .iter()
                    .map(|(id, name, explain)| {
                        let mut e = VarDictionary::new();
                        e.set("id", &g(id));
                        e.set("name", &g(name));
                        e.set("explain", &g(explain));
                        e.to_variant()
                    })
                    .collect();
                d.set("choices", &choices);
                d.set("explain", &g(&p.explain));
                d.set("level_text", &g(&p.level_text));
                d.set(
                    "pending_text",
                    &g(&p
                        .pending_level
                        .filter(|_| p.kind != PolicyKind::Allocation)
                        .and_then(|l| c.policy_level_text(&p.id, l))
                        .unwrap_or_default()),
                );
                d.set("pending", p.pending_seasons > 0);
                d.set("pending_level", p.pending_level.unwrap_or(-1.0));
                d.set(
                    "pending_choice",
                    &g(p.pending_choice.as_deref().unwrap_or("")),
                );
                d.set("pending_seasons", i64::from(p.pending_seasons));
                d.set("enforcement", p.enforcement);
                d.set("delay_seasons", i64::from(p.delay_seasons));
                d.set("capital_cost", p.capital_cost);
                d.set("planned", p.planned);
                // The order would be a motion: in opposition, or a junior partner outside its field.
                d.set("by_motion", c.law_by_motion(&p.id));
                d.set("health", matches!(p.kind, PolicyKind::PublicHealth));
                // Rules for buildings (section "Towns and buildings"): the water-saving
                // building code, the building ban in flood zones, the settlement boundaries and
                // the land-take cap.
                d.set(
                    "buildings",
                    matches!(
                        p.kind,
                        PolicyKind::BuildingCode
                            | PolicyKind::FloodZoneBan
                            | PolicyKind::SettlementBoundaries
                            | PolicyKind::LandTakeCap
                    ),
                );
                // Rules for fields and roads (section "Land, fields and roads"): soil protection,
                // the fertiliser limit, the road-salt limit and the groundwater protection zones.
                d.set(
                    "land",
                    matches!(
                        p.kind,
                        PolicyKind::SoilProtection
                            | PolicyKind::DrainageBan
                            | PolicyKind::FertiliserLimit
                            | PolicyKind::RoadSaltLimit
                            | PolicyKind::GroundwaterProtection
                    ),
                );
                d.set(
                    "water",
                    matches!(
                        p.kind,
                        PolicyKind::Allocation
                            | PolicyKind::EnvFlow
                            | PolicyKind::PumpingQuota
                            | PolicyKind::WellLevelRule
                            | PolicyKind::Tariff
                            | PolicyKind::Grants
                    ),
                );
                // Energy and hydropower (section "Energy and hydropower"): carbon price,
                // residual flow, peaking limit, wind and solar programme.
                d.set(
                    "energy",
                    matches!(
                        p.kind,
                        PolicyKind::CarbonPrice
                            | PolicyKind::ResidualFlow
                            | PolicyKind::PeakingLimit
                            | PolicyKind::Renewables
                    ),
                );
                d.set(
                    "transport",
                    matches!(p.kind, PolicyKind::NationalTicket | PolicyKind::StateTicket),
                );
                // Food and trade (section "Food and trade"): crop choice, irrigation
                // programme, domestic sourcing, food reserve.
                d.set(
                    "food",
                    matches!(
                        p.kind,
                        PolicyKind::CropChoice
                            | PolicyKind::IrrigationProgramme
                            | PolicyKind::FoodSourcing
                            | PolicyKind::FoodReserve
                    ),
                );
                d.to_variant()
            })
            .collect()
    }

    /// A level of the numeric policy `id` as a sentence for the player ("" if unknown), from
    /// `[policy.display]` of `policies.toml`.
    #[func]
    fn policy_level_text(&self, id: GString, level: f64) -> GString {
        self.campaign
            .as_ref()
            .and_then(|c| c.policy_level_text(&id.to_string(), level))
            .map_or_else(GString::new, |t| g(&t))
    }

    /// Capital, delay and money of enacting a law (`choice` "" for level policies). In opposition
    /// (`motion`) those of a motion, with its `chance` and the `level` of the compromise.
    #[func]
    fn quote_policy(&self, id: GString, level: f64, choice: GString) -> VarDictionary {
        let Some(c) = self.campaign.as_ref() else {
            return error_dict("not loaded");
        };
        let choice = choice.to_string();
        match c.quote_policy(
            &id.to_string(),
            level,
            (!choice.is_empty()).then_some(choice.as_str()),
        ) {
            Ok((capital, delay, money)) => {
                let mut d = VarDictionary::new();
                d.set("ok", true);
                d.set("capital", capital);
                d.set("delay_seasons", i64::from(delay));
                d.set("money_meur", money);
                d.set("have_capital", c.state().political_capital);
                // In opposition the order is a motion: its chance and the compromise.
                let motion = c.quote_motion(
                    &id.to_string(),
                    level,
                    (!choice.is_empty()).then_some(choice.as_str()),
                );
                let motion = motion.and_then(Result::ok);
                d.set("motion", motion.is_some());
                let level = motion.as_ref().map_or(level, |m| m.level);
                d.set("chance", motion.as_ref().map_or(1.0, |m| m.probability));
                if let Some(v) = motion.as_ref().and_then(|m| m.vote.as_ref()) {
                    crate::politics_api::vote(&mut d, c, v);
                }
                crate::politics_api::law_hints(
                    &mut d,
                    c,
                    &id.to_string(),
                    level,
                    (!choice.is_empty()).then_some(choice.as_str()),
                );
                d.set("level", level);
                let (approval, enforcement) = c.policy_effects(
                    &id.to_string(),
                    level,
                    (!choice.is_empty()).then_some(choice.as_str()),
                );
                let list: VarArray = approval
                    .iter()
                    .map(|(name, points)| {
                        let mut e = VarDictionary::new();
                        e.set("group", &g(name));
                        e.set("points", *points);
                        e.to_variant()
                    })
                    .collect();
                d.set("approval", &list);
                d.set("enforcement_meur_year", enforcement);
                d
            }
            Err(e) => error_dict(&e),
        }
    }

    #[func]
    fn plan_policy(&mut self, id: GString, level: f64, choice: GString) -> GString {
        let Some(c) = self.campaign.as_mut() else {
            return g("not loaded");
        };
        let choice = choice.to_string();
        match c.plan_policy(
            &id.to_string(),
            level,
            (!choice.is_empty()).then_some(choice.as_str()),
        ) {
            Ok(()) => GString::new(),
            Err(e) => g(&e),
        }
    }

    #[func]
    fn plan_repeal(&mut self, id: GString) -> GString {
        match self
            .campaign
            .as_mut()
            .map(|c| c.plan_repeal(&id.to_string()))
        {
            Some(Ok(())) => GString::new(),
            Some(Err(e)) => g(&e),
            None => g("not loaded"),
        }
    }

    #[func]
    fn unplan_policy(&mut self, id: GString) -> bool {
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan_policy(&id.to_string()))
    }

    /// Preview ghost of a law in force from the next season.
    #[func]
    fn preview_policy(&mut self, id: GString, level: f64, choice: GString) -> VarDictionary {
        let (id, choice) = (id.to_string(), choice.to_string());
        self.with(|c, game| {
            c.preview_policy(
                game,
                &id,
                level,
                (!choice.is_empty()).then_some(choice.as_str()),
            )
        })
        .map_or_else(
            || error_dict("not loaded"),
            |r| r.map_or_else(|e| error_dict(&e), |p| preview_dict(&p)),
        )
    }

    /// Sector names in the default priority order.
    #[func]
    fn sector_names(&self) -> PackedStringArray {
        Sector::ALL.iter().map(|s| g(sector_name(*s))).collect()
    }
}
