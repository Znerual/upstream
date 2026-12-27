//! GDScript face of the preview "with and without a work" (`actions/trial.rs`): a further `#[godot_api]` block of
//! `UpstreamActions`. The copies are taken on the main thread (some hundredths of a second), the seasons are played on threads;
//! the front end polls (`frontend/scripts/work_preview.gd`).

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use godot::classes::Os;
use godot::prelude::*;

use upstream_game::{economy2::effect::Parts, modes::Prediction};

use upstream_sim::observe::{observation::MissingReason, stations::Measurand};

use crate::actions::trial::{self, Outcome, Place, Quantity, Subject, Trial, Watch};
use crate::actions_api::{UpstreamActions, action_of};
use crate::knowledge_state::relative;

/// Newest state of the result, and why there is none.
#[derive(Default)]
struct Shared {
    outcome: Option<Outcome>,
    error: String,
    /// Changes with every new state.
    version: i64,
}

fn open(m: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Job {
    /// The work or law, whether it is played as ordered, and the unit it is for.
    subject: Subject,
    ordered: bool,
    here: usize,
    watch: Arc<Watch>,
    shared: Arc<Mutex<Shared>>,
    steps: usize,
    handle: JoinHandle<()>,
}

/// The preview that runs or ran last, and those that were stopped and end with their season.
#[derive(Default)]
pub(crate) struct Trials {
    job: Option<Job>,
    ending: Vec<JoinHandle<()>>,
}

impl Trials {
    pub(crate) fn stop(&mut self) {
        self.ending.retain(|h| !h.is_finished());
        if let Some(j) = self.job.take() {
            j.watch.stop.store(true, Ordering::Relaxed);
            self.ending.push(j.handle);
        }
    }
}

impl Drop for Trials {
    /// The threads run code of this library: leaving the game waits for the end of their season.
    fn drop(&mut self) {
        self.stop();
        for h in self.ending.drain(..) {
            let _ = h.join();
        }
    }
}

impl UpstreamActions {
    /// Whether the player's network and research show a quantity of the preview.
    fn knows(&self, q: Quantity) -> bool {
        q.view().is_none_or(|(view, level)| {
            self.sim.as_ref().is_some_and(|s| {
                let info = s.bind().view_info(view.into());
                let has = info.get("level").and_then(|v| v.try_to::<i64>().ok());
                has.unwrap_or(0) >= i64::from(level)
            })
        })
    }

    /// What the preview expects of a work, when the last one was for exactly this work and has a result.
    pub(crate) fn expected(&self, kind: &str, params: &VarDictionary) -> Option<Vec<Prediction>> {
        let job = self.trials.job.as_ref()?;
        let action = action_of(kind, params, self.campaign.as_ref()?.units()).ok()?;
        let s = open(&job.shared);
        let same = !job.ordered && job.subject == Subject::Work(action);
        let outcome = s.outcome.as_ref().filter(|_| same)?;
        Some(outcome.predictions(job.here, |q| self.knows(q)))
    }

    /// Takes the copies and plays them on a thread; "" or why there is no preview.
    fn launch(&mut self, subject: Subject, ordered: bool) -> GString {
        self.trials.stop();
        let trial: Trial = match self.with(|c, game| c.trial_of(game, &subject, trial::COURSES)) {
            Some(Ok(t)) => t,
            Some(Err(e)) => return GString::from(&e),
            None => return "not loaded".into(),
        };
        let trial = if ordered { trial.as_ordered() } else { trial };
        // -1 or nothing where the system does not tell.
        let free = Os::singleton()
            .get_memory_info()
            .get("available")
            .and_then(|v| v.try_to::<i64>().ok())
            .and_then(|v| u64::try_from(v).ok());
        let trial = trial.with_memory(free.unwrap_or(u64::MAX));
        let (watch, shared) = (Arc::new(Watch::default()), Arc::new(Mutex::default()));
        let (steps, here) = (trial.steps(), trial.here());
        let (w, s) = (watch.clone(), Arc::clone(&shared));
        let handle = std::thread::Builder::new()
            .name("upstream-trial".into())
            .stack_size(16 << 20)
            .spawn(move || {
                let show = |o: &Outcome| {
                    let mut s = open(&s);
                    s.outcome = Some(o.clone());
                    s.version += 1;
                };
                if let Err(e) = trial.play(&w, show) {
                    open(&s).error = e;
                }
            });
        match handle {
            Ok(handle) => {
                self.trials.job = Some(Job {
                    subject,
                    ordered,
                    here,
                    watch,
                    shared,
                    steps,
                    handle,
                });
                GString::new()
            }
            Err(e) => GString::from(&format!("cannot start the preview: {e}")),
        }
    }
}

fn numbers(v: &[f64]) -> PackedFloat64Array {
    v.iter().copied().collect()
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Starts the preview of a work, `kind` and `params` as for `quote`; one that runs is stopped. Returns "" or why there is none.
    /// Neither the campaign nor its save changes. With `as_ordered` true in `params` the work is ordered now and takes its building
    /// time and cost; else it counts as finished.
    #[func]
    fn start_trial(&mut self, kind: GString, params: VarDictionary) -> GString {
        let ordered = params
            .get("as_ordered")
            .and_then(|v| v.try_to::<bool>().ok())
            .unwrap_or(false);
        let Some(units) = self.campaign.as_ref().map(|c| c.units()) else {
            return "not loaded".into();
        };
        match action_of(&kind.to_string(), &params, units) {
            Ok(action) => self.launch(Subject::Work(action), ordered),
            Err(e) => {
                self.trials.stop();
                GString::from(&e)
            }
        }
    }

    /// The same for a law, `level` and `choice` as for `quote_policy`: in force and obeyed from the first day. Rows of the country only.
    #[func]
    fn start_law_trial(&mut self, id: GString, level: f64, choice: GString) -> GString {
        let choice = Some(choice.to_string()).filter(|c| !c.is_empty());
        let id = id.to_string();
        self.launch(Subject::Law { id, level, choice }, false)
    }

    /// What a planned station would tell about the season just played, `params` as for `quote`: `error`, or `wide` (it serves the
    /// whole country) and `rows` with `name`, `unit` of the uncertainty, `now` and `with` (one sigma at the place, for a wide
    /// product the middle one of all places; -1: no value), `why` ("" or why it cannot measure there), `first_values` and `better`
    /// (other places). The values themselves are not given away.
    #[func]
    fn station_preview(&mut self, params: VarDictionary) -> VarDictionary {
        let gains = self.with(|c, game| {
            let action = action_of("station", &params, c.units())?;
            Ok::<_, String>((action.site_unit().is_none(), c.station_gain(game, &action)?))
        });
        let mut d = VarDictionary::new();
        let (wide, gains) = match gains {
            Some(Ok(g)) => g,
            Some(Err(e)) => {
                d.set("error", e);
                return d;
            }
            None => {
                d.set("error", "not loaded");
                return d;
            }
        };
        let mut rows = Array::<VarDictionary>::new();
        for g in &gains {
            let share = relative(g.measurand);
            let figure = |v: Option<f64>| v.map_or(-1.0, |v| if share { 100.0 * v } else { v });
            let mut x = VarDictionary::new();
            x.set("name", crate::actions::measurand_words(g.measurand));
            x.set(
                "unit",
                match g.measurand {
                    _ if share => "%",
                    Measurand::GroundwaterHead => "m",
                    _ => "°C",
                },
            );
            x.set("now", figure(g.now));
            x.set("with", figure(g.with));
            x.set(
                "why",
                match g.missing {
                    None if g.none => "there was none in this season",
                    None => "",
                    Some(MissingReason::NotPresent) => "there is no such water here",
                    Some(MissingReason::BelowResolution) => "the area is too small for it",
                    Some(MissingReason::NoOverpass) => "it passes too rarely",
                    Some(MissingReason::SensorFailure) => "the sensor failed",
                },
            );
            x.set("first_values", g.first_values as i64);
            x.set("better", g.better as i64);
            rows.push(&x);
        }
        d.set("error", "");
        d.set("wide", wide);
        d.set("rows", &rows);
        d
    }

    /// The preview now: `law` (it is about a law, not a work), `running`, `played` of `steps` seasons, `error`, `version` (changes with every new result), and once the first
    /// course of the weather is played `courses` (planned), `done` (played), `season` and `year` (first), `seasons`, `capex_meur`,
    /// `build_seasons`, `running_meur_year`, `state` (index into `states` of `economy_places`, -1: none), `rows` and, for a work that
    /// protects a place, `flood` (`years`, `flow_m3s`, `damage_meur` and `people` as `[without, with]`). A row: `id`, `place` ("here",
    /// "state", "country"), `name`, `unit`, `known` (the player can know the values), `purpose` (the work is built for it), `without` and `with`: one value per course. `gdp_parts`, only with the economic model: the difference of the output of the
    /// country, million EUR a year, one value per course: `total` = `capital` (the building itself as public water capital) + `season` (losses of
    /// the seasons played) + `aftermath` (lasting losses of floods and shortages) + `other`. Empty without a preview.
    #[func]
    fn trial_state(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(j) = &self.trials.job else {
            return d;
        };
        let running = !j.handle.is_finished();
        let s = open(&j.shared);
        d.set("law", matches!(j.subject, Subject::Law { .. }));
        d.set("running", running);
        d.set("played", j.watch.played.load(Ordering::Relaxed) as i64);
        d.set("steps", j.steps as i64);
        d.set("version", s.version);
        let lost = !running && s.outcome.is_none() && s.error.is_empty();
        let error = if lost {
            "the preview stopped with an internal error"
        } else {
            s.error.as_str()
        };
        d.set("error", error);
        let Some(o) = &s.outcome else {
            return d;
        };
        d.set("courses", o.courses as i64);
        d.set("done", o.rows.first().map_or(0, |r| r.with.len()) as i64);
        d.set("season", o.from.0.name());
        d.set("year", i64::from(o.from.1));
        d.set("seasons", o.seasons as i64);
        d.set("capex_meur", o.capex_meur);
        d.set("build_seasons", i64::from(o.build_seasons));
        d.set("running_meur_year", o.running_meur_year);
        d.set("state", o.state.map_or(-1, |s| s as i64));
        let mut rows: Array<VarDictionary> = Array::new();
        for r in &o.rows {
            let mut x = VarDictionary::new();
            x.set("id", r.quantity.id());
            x.set(
                "place",
                match r.place {
                    Place::Here => "here",
                    Place::State(_) => "state",
                    Place::Country => "country",
                },
            );
            x.set("purpose", r.purpose);
            let (name, unit) = r.quantity.words();
            x.set("name", name);
            x.set("unit", unit);
            x.set("known", self.knows(r.quantity));
            x.set("without", &numbers(&r.without));
            x.set("with", &numbers(&r.with));
            rows.push(&x);
        }
        d.set("rows", &rows);
        if !o.gdp_parts.is_empty() {
            let means: Vec<Parts> = o.gdp_parts.iter().map(|c| Parts::mean(c)).collect();
            let of = |f: fn(&Parts) -> f64| means.iter().map(f).collect::<PackedFloat64Array>();
            let mut x = VarDictionary::new();
            x.set("total", &of(|p| p.total));
            x.set("capital", &of(|p| p.capital));
            x.set("season", &of(|p| p.season));
            x.set("aftermath", &of(|p| p.aftermath));
            x.set("other", &of(|p| p.other));
            d.set("gdp_parts", &x);
        }
        if let Some(f) = &o.design_flood {
            let mut x = VarDictionary::new();
            x.set("years", f.years);
            x.set("flow_m3s", f.flow_m3s);
            x.set("damage_meur", &numbers(&f.damage_meur));
            x.set("people", &numbers(&f.people));
            d.set("flood", &x);
        }
        d
    }

    /// Stops the preview; its threads end with the season they play.
    #[func]
    fn stop_trial(&mut self) {
        self.trials.stop();
    }
}
