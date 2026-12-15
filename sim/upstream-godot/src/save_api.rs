//! GDScript face of the saved campaigns: a further `#[godot_api]` block of `UpstreamActions`
//! (file format and checks: [`crate::save`]; windows: `frontend/scripts/saves.gd`).

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use godot::prelude::*;

use crate::{
    UpstreamSim,
    actions_api::UpstreamActions,
    load_thread::{CampaignSpec, LoadJob, LoadSpec},
    save::{self, Origin, Packed, SaveHeader},
};

/// A save being compressed and written on its own thread.
struct Writing {
    path: PathBuf,
    handle: JoinHandle<Result<u64, String>>,
}

/// What `UpstreamActions` keeps for saving.
#[derive(Default)]
pub(crate) struct Saves {
    origin: Option<Origin>,
    /// Header and front-end state of the save the campaign came from.
    saved: Option<(SaveHeader, String)>,
    writing: Option<Writing>,
    /// Path and outcome of the last write: the file size in bytes or the error.
    written: Option<(PathBuf, Result<u64, String>)>,
}

impl Saves {
    pub(crate) fn loaded(&mut self, origin: Option<Origin>, saved: Option<(SaveHeader, String)>) {
        self.origin = origin;
        self.saved = saved;
    }

    /// Waits for a running write.
    fn finish(&mut self) {
        if let Some(w) = self.writing.take() {
            let result = w
                .handle
                .join()
                .unwrap_or_else(|_| Err("the save stopped with an internal error".into()));
            self.written = Some((w.path, result));
        }
    }

    fn write(&mut self, packed: Packed, path: PathBuf, wait: bool) {
        self.finish();
        if wait {
            let result = packed.write(&path);
            self.written = Some((path, result));
            return;
        }
        let target = path.clone();
        match std::thread::Builder::new()
            .name("upstream-save".into())
            .spawn(move || packed.write(&target))
        {
            Ok(handle) => self.writing = Some(Writing { path, handle }),
            Err(e) => self.written = Some((path, Err(format!("cannot start saving: {e}")))),
        }
    }
}

impl Drop for Saves {
    /// Leaving the game waits for a save that is being written.
    fn drop(&mut self) {
        self.finish();
    }
}

fn header_dict(h: &SaveHeader) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("ok", true);
    d.set("error", "");
    d.set("label", h.label.as_str());
    d.set("package", h.package.as_str());
    d.set("title", h.title.as_str());
    d.set("region", h.region.as_str());
    d.set("year", i64::from(h.year));
    d.set("season", h.season.as_str());
    let date = h
        .date
        .map(|d| format!("{:04}-{:02}-{:02}", d.year, d.month, d.day));
    d.set("date", date.unwrap_or_default().as_str());
    d.set("seasons_played", i64::from(h.seasons_played));
    d.set("planned", h.planned as i64);
    d.set("score", h.score.unwrap_or(f64::NAN));
    d.set("over", h.over);
    d.set("run_name", h.run_name.as_str());
    d.set("compute", h.compute_label.as_str());
    d.set("version", h.version.as_str());
    d.set("saved_at", h.saved_at as i64);
    d
}

fn failure(error: &str) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("ok", false);
    d.set("error", error);
    d
}

fn file(path: &GString) -> PathBuf {
    PathBuf::from(path.to_string())
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Saves the campaign to the file `path` (absolute) under the name `label`; `title` is the
    /// name of the catchment, `frontend` the state of the front end (a text), given back by
    /// `loaded_save()`. The state is taken at once; with `wait` false it is compressed and
    /// written on another thread (`save_result`). Returns "" or why nothing was saved.
    #[func]
    fn save_campaign(
        &mut self,
        path: GString,
        label: GString,
        title: GString,
        frontend: GString,
        wait: bool,
    ) -> GString {
        let packed = {
            let (Some(c), Some(sim), Some(origin)) =
                (&self.campaign, &self.sim, &self.saves.origin)
            else {
                return "no campaign is running".into();
            };
            let sim = sim.bind();
            let Some(game) = sim.game.as_ref() else {
                return "no campaign is running".into();
            };
            save::pack(
                c,
                game,
                origin,
                &label.to_string(),
                &title.to_string(),
                &frontend.to_string(),
            )
        };
        match packed {
            Ok(p) => {
                self.saves.write(p, file(&path), wait);
                match &self.saves.written {
                    Some((_, Err(e))) if self.saves.writing.is_none() => GString::from(e),
                    _ => GString::new(),
                }
            }
            Err(e) => GString::from(&e),
        }
    }

    /// The last save: `busy` (still being written), then `ok`, `error`, `path` and `bytes`. With
    /// nothing saved yet `path` is "".
    #[func]
    fn save_result(&mut self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some(w) = &self.saves.writing {
            if !w.handle.is_finished() {
                d.set("busy", true);
                return d;
            }
            self.saves.finish();
        }
        d.set("busy", false);
        let (path, ok, error, bytes) = match &self.saves.written {
            Some((p, Ok(n))) => (p.to_string_lossy().into_owned(), true, "", *n),
            Some((p, Err(e))) => (p.to_string_lossy().into_owned(), false, e.as_str(), 0),
            None => (String::new(), true, "", 0),
        };
        d.set("path", path.as_str());
        d.set("ok", ok);
        d.set("error", error);
        d.set("bytes", bytes as i64);
        d
    }

    /// Ends the campaign and frees its memory (before another save is loaded); a save still being
    /// written is finished first.
    #[func]
    fn unload(&mut self) {
        self.saves.finish();
        self.saves.loaded(None, None);
        self.campaign = None;
        if let Some(mut sim) = self.sim.take() {
            let mut s = sim.bind_mut();
            s.game = None;
            s.views = None;
            s.last = None;
        }
    }

    /// What the save at `path` says about itself, without reading its state: `ok`, `error`,
    /// `label`, `package`, `title`, `region`, `year` and `season` of the next turn, `date` (its
    /// first day), `seasons_played`, `planned` (orders of the open plan),
    /// `score` (NaN before the first season), `over`, `run_name` (mode in words), `compute`, `version`, `saved_at` (Unix
    /// seconds).
    #[func]
    fn save_header(&self, path: GString) -> VarDictionary {
        match save::read_header(&file(&path)) {
            Ok(h) => header_dict(&h),
            Err(e) => failure(&e),
        }
    }

    /// Whether the save at `path` can go on with the package in `dir` and the tables in
    /// `regions_dir`: `ok`, `error` (why not) and `warnings` (what has changed since).
    #[func]
    fn check_save(&self, path: GString, dir: GString, regions_dir: GString) -> VarDictionary {
        let result = save::read_header(&file(&path)).and_then(|h| {
            save::check(
                &h,
                Path::new(&dir.to_string()),
                Path::new(&regions_dir.to_string()),
            )
        });
        match result {
            Ok(warnings) => {
                let mut d = failure("");
                d.set("ok", true);
                let list: PackedStringArray = warnings.iter().map(GString::from).collect();
                d.set("warnings", &list);
                d
            }
            Err(e) => failure(&e),
        }
    }

    /// Starts loading the save at `path` with the package in `dir` on a worker thread, as
    /// `start_load` does; poll `load_progress()` and call `finish_load()`.
    #[func]
    fn start_load_save(
        &mut self,
        sim: Gd<UpstreamSim>,
        dir: GString,
        regions_dir: GString,
        path: GString,
    ) -> GString {
        let spec = LoadSpec {
            dir: dir.to_string().into(),
            // Region, seed and demand factor come from the save.
            campaign: Some(CampaignSpec {
                regions_dir: regions_dir.to_string().into(),
                region: String::new(),
                seed: 0,
                demand_stress: 0.0,
                run: upstream_game::modes::RunSetup::default(),
            }),
            regions_dir: None,
            save: Some(file(&path)),
        };
        match LoadJob::start(spec) {
            Ok(job) => {
                self.job = Some((job, sim));
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// The save the running campaign was loaded from: its header (`save_header`), `frontend` (the
    /// state of the front end) and `path_warning` (another computing path runs now, else "").
    /// Empty for a new campaign.
    #[func]
    fn loaded_save(&self) -> VarDictionary {
        let Some((header, frontend)) = &self.saves.saved else {
            return VarDictionary::new();
        };
        let mut d = header_dict(header);
        d.set("frontend", frontend.as_str());
        let gpu = self
            .sim
            .as_ref()
            .is_some_and(|s| s.bind().game.as_ref().is_some_and(|g| g.compute.is_gpu()));
        let warning = save::path_warning(header, gpu).unwrap_or_default();
        d.set("path_warning", warning.as_str());
        d
    }
}
