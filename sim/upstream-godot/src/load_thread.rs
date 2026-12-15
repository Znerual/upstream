//! Loading a package on a worker thread, so that the front end keeps drawing a loading screen.
//!
//! [`LoadJob::start`] spawns a thread that runs the same loading code as the synchronous
//! `UpstreamSim.load` and `UpstreamActions.load` ([`load`]): the package, the campaign with the
//! player actions when the region tables are given, the spin-up, the climate and the map views.
//! The thread owns plain Rust values only (no Godot objects); the main thread polls the
//! [`Progress`] handle and, once [`LoadJob::is_finished`], takes the result with
//! [`LoadJob::join`] and installs it into the Godot classes.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use crate::{
    actions::Campaign,
    climate_game,
    game::{self, Game},
    landscape::Landscape,
    load_progress::{Progress, Snapshot, Stage},
    package::Package,
    views_godot::Runtime,
};

/// Stack of the loading thread, bytes (the synchronous load runs on the main thread with its
/// 8 MiB; the spin-up does not recurse deeply, this leaves margin).
const STACK_BYTES: usize = 16 << 20;

/// What to load.
#[derive(Clone, Debug)]
pub struct LoadSpec {
    /// Package directory.
    pub dir: PathBuf,
    /// With player actions: `regions/` with `common/` and the region, the region, the run seed
    /// and the sandbox demand factor (`<= 0`: none).
    pub campaign: Option<CampaignSpec>,
    /// Without player actions: `regions/` for the flood rules of the Floodplains view (`None`:
    /// the view has no restorable floodplain).
    pub regions_dir: Option<PathBuf>,
    /// A save to continue (with `campaign`, whose seed and demand factor the save replaces).
    pub save: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct CampaignSpec {
    pub regions_dir: PathBuf,
    pub region: String,
    pub seed: u64,
    pub demand_stress: f64,
    /// Mode of the run (`UpstreamActions.configure_run`); the default is the full campaign.
    pub run: upstream_game::modes::RunSetup,
}

/// A loaded package.
pub(crate) struct Loaded {
    pub campaign: Option<Campaign>,
    pub game: Game,
    pub views: Runtime,
    /// Where the parameters came from (`UpstreamSim.params_source`).
    pub params_source: String,
    /// Header of the save and the front end's state in it, when a save was loaded.
    pub saved: Option<(crate::save::SaveHeader, String)>,
    /// What the campaign was loaded from (with player actions), for its saves.
    pub origin: Option<crate::save::Origin>,
}

/// Loads `spec`, reporting to `progress`; the same code for the worker thread and the
/// synchronous calls.
pub(crate) fn load(spec: &LoadSpec, progress: &Progress) -> Result<Loaded, String> {
    let dir = spec.dir.as_path();
    if let (Some(path), Some(c)) = (&spec.save, &spec.campaign) {
        return load_save(dir, c, path, progress);
    }
    let (campaign, mut game, source) = match &spec.campaign {
        Some(c) => {
            let (mut campaign, game) =
                Campaign::load_run(dir, &c.regions_dir, &c.region, c.seed, &c.run, progress)?;
            if c.demand_stress > 0.0 {
                campaign.set_demand_stress(c.demand_stress);
            }
            (
                Some(campaign),
                game,
                "params.txt with water use and player actions".to_string(),
            )
        }
        None => {
            let (game, source) = load_game(dir, spec.regions_dir.as_deref(), progress)?;
            (None, game, source)
        }
    };
    progress.within(0.3, || "map views, towns and industry".into());
    let views = Runtime::new(dir, &mut game)?;
    progress.done();
    Ok(Loaded {
        campaign,
        game,
        views,
        params_source: source,
        saved: None,
        origin: spec
            .campaign
            .as_ref()
            .map(|c| crate::save::Origin::new(dir, &c.regions_dir, &c.region, c.seed)),
    })
}

/// Continues the campaign of the save at `path`.
fn load_save(
    dir: &Path,
    c: &CampaignSpec,
    path: &Path,
    progress: &Progress,
) -> Result<Loaded, String> {
    progress.stage(Stage::Reading, "the saved campaign");
    let (header, campaign, game, frontend) =
        crate::save::load(path, dir, &c.regions_dir, progress)?;
    progress.within(0.6, || "map views, towns and industry".into());
    let views = Runtime::resumed(dir, &game)?;
    let origin = crate::save::Origin::new(dir, &c.regions_dir, &header.region, header.seed);
    progress.done();
    Ok(Loaded {
        campaign: Some(campaign),
        game,
        views,
        params_source: "params.txt with water use and player actions".to_string(),
        saved: Some((header, frontend)),
        origin: Some(origin),
    })
}

/// The basin without player actions (no demand tables needed): landscape layers when the
/// package has them, the spin-up and the climate.
fn load_game(
    dir: &Path,
    regions_dir: Option<&Path>,
    progress: &Progress,
) -> Result<(Game, String), String> {
    progress.stage(Stage::Reading, "units, links and parameters");
    let package = Package::load_with_progress(dir, progress)?;
    progress.within(0.85, || "landscape layers".into());
    // Landscape layers (glaciers, land cover, wetlands, ...) also without demand tables.
    let landscape = Landscape::load(dir, &package)?;
    let source = if package.karst.is_some() {
        "params.txt (land, velocity, aquifer and karst)"
    } else if package.aquifer.is_some() {
        "params.txt (land, velocity and aquifer)"
    } else {
        "params.txt (land and velocity, conceptual lower zone)"
    };
    let mut game = match landscape {
        Some(l) => {
            Game::with_landscape_only_progress(package, game::DEFAULT_WARMUP_YEARS, l, progress)?
        }
        None => Game::new(package, game::DEFAULT_WARMUP_YEARS)?,
    };
    // The computing path (`compute.rs`); a landscape-only package has no previews to size.
    let compute = crate::compute::open(crate::compute::setting(), None, 0);
    crate::compute::attach(&mut game, compute);
    // The restorable floodplain of the Floodplains view needs the flood statistics of the player
    // actions; without them the view is left out.
    if let Some(regions) = regions_dir {
        progress.stage(Stage::FloodRecord, "river flow of the record");
        let params =
            crate::water::ActionParams::load(&regions.join("common").join("actions.toml"))?;
        let potential = crate::actions::flood_land::restorable_floodplain_all(
            &game,
            &params.flood,
            &crate::landscape_actions::LandscapeRules::shared().floodplain,
            Some(dir),
            progress,
        );
        let owners = game.package().owners.as_ref();
        game.facts.governed = (0..potential.len())
            .map(|u| owners.is_none_or(|o| o.neighbour[u].is_none()))
            .collect();
        game.facts.floodplain_potential_ha = potential;
    }
    progress.stage(Stage::Views, "climate of the game");
    climate_game::attach(&mut game, dir)?;
    Ok((game, source.to_string()))
}

/// A load running on a worker thread.
pub(crate) struct LoadJob {
    progress: Progress,
    handle: Option<JoinHandle<Result<Loaded, String>>>,
}

impl LoadJob {
    /// Starts loading `spec` on a new thread.
    pub fn start(spec: LoadSpec) -> Result<Self, String> {
        let progress = Progress::shared();
        let p = progress.clone();
        let handle = std::thread::Builder::new()
            .name("upstream-load".into())
            .stack_size(STACK_BYTES)
            .spawn(move || load(&spec, &p))
            .map_err(|e| format!("cannot start the loading thread: {e}"))?;
        Ok(Self {
            progress,
            handle: Some(handle),
        })
    }

    /// The present progress.
    pub fn snapshot(&self) -> Option<Snapshot> {
        self.progress.snapshot()
    }

    /// Whether the thread has ended (with a result or an error).
    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits for the thread and returns what it loaded.
    pub fn join(mut self) -> Result<Loaded, String> {
        let handle = self.handle.take().ok_or("the load was already taken")?;
        handle
            .join()
            .unwrap_or_else(|_| Err("the loading thread stopped with an internal error".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A load that fails on the worker thread hands its error to the main thread; the progress
    /// handle stays readable meanwhile.
    #[test]
    fn a_failed_load_reports_its_error() {
        let spec = LoadSpec {
            dir: std::env::temp_dir().join("upstream-no-such-package"),
            campaign: None,
            regions_dir: None,
            save: None,
        };
        let job = LoadJob::start(spec).unwrap();
        assert!(job.snapshot().is_some());
        while !job.is_finished() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let err = job.join().err().expect("a missing package cannot load");
        assert!(err.contains("basin.json"), "{err}");
    }
}
