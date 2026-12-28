//! Saved campaigns: the state of a running campaign in one file (`docs/modules/save.md`).
//!
//! A save holds what the game changes ([`upstream_sim::snapshot`]: every field of the campaign,
//! the game and the basin is listed as state or as static data, checked by the compiler). Tables,
//! forcing, terrain and parameters are read again from the package and the region tables when the
//! save is loaded ([`crate::actions::Campaign::resume_run`]); nothing is simulated then.
//!
//! File, little endian:
//!
//! | Part | Content |
//! |---|---|
//! | 8 bytes | `UPSTRSAV` |
//! | u32 | format version ([`FORMAT`]) |
//! | u32, bytes | length and content of the header ([`SaveHeader`], MessagePack with field names) |
//! | u64, bytes | length and content of the state (zstd of MessagePack with field names) |
//! | 32 bytes | SHA-256 of everything before |
//!
//! [`read_header`] reads only the header and the file length (list of saves); [`read`] also checks
//! the checksum and decodes the state. A file that is cut, changed or of another format is
//! refused. [`check`] compares the header with the package and the tables at hand: what cannot
//! work is refused, what may change the course of the campaign is a warning.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use upstream_sim::snapshot::Snapshot;

use crate::{actions::Campaign, calendar::Date, game::Game, package::Package};

const MAGIC: &[u8; 8] = b"UPSTRSAV";

/// Version of the file layout and of the meaning of the state. Raise it when an older save cannot
/// be loaded correctly any more; a new field with a default does not need it.
pub const FORMAT: u32 = 1;

/// zstd level of the state: higher levels cost more time than they save bytes.
const LEVEL: i32 = 3;
const CHECKSUM: usize = 32;
/// Largest header that is read, bytes (the header holds a few short texts).
const MAX_HEADER: u32 = 1 << 20;

/// File ending of the saves.
pub const ENDING: &str = "upsave";

/// What the save windows show and what decides whether the save fits. New fields need no new
/// [`FORMAT`]: a field missing in an older file takes its default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveHeader {
    /// Name the player gave the save.
    pub label: String,
    /// Folder name of the package and the name of the catchment for the player.
    pub package: String,
    pub title: String,
    pub region: String,
    /// [`package_fingerprint`] of the package and `flood_cache::tables_fingerprint` of the tables.
    pub package_fingerprint: String,
    pub tables_fingerprint: String,
    pub units: usize,
    /// [`network_fingerprint`]: the units and their river and groundwater links.
    pub network: String,
    /// Version and source fingerprint (`build.rs`) of the library that wrote the save.
    pub version: String,
    pub build: String,
    /// First day of the season to play next.
    pub date: Option<Date>,
    /// Year and name of that season.
    pub year: i32,
    pub season: String,
    pub seasons_played: u32,
    /// Orders of the open plan (not yet paid).
    pub planned: usize,
    /// Score, `None` before the first season.
    pub score: Option<f64>,
    /// The campaign has ended.
    pub over: bool,
    /// Where the seasons ran: `cpu`, in saves until 2026-12-15 also `gpu`, and its label for the
    /// player.
    pub compute: String,
    pub compute_label: String,
    pub seed: u64,
    /// Mode, years and levers of the run: the start year and the emissions path decide how the
    /// campaign is built. The default is the standard campaign (saves older than the modes).
    #[serde(default = "upstream_game::modes::RunSetup::before_the_modes")]
    pub run: upstream_game::modes::RunSetup,
    /// Name of the run for the player ("Scenario: The dry years").
    pub run_name: String,
    /// Time of saving, seconds since 1970-01-01 UTC.
    pub saved_at: u64,
}

#[derive(Serialize)]
struct StateRef<'a> {
    campaign: <Campaign as Snapshot>::Ref<'a>,
    game: <Game as Snapshot>::Ref<'a>,
    frontend: &'a str,
}

/// The state of a saved campaign, read but not yet put into a game.
#[derive(Deserialize)]
pub struct SavedCampaign {
    campaign: <Campaign as Snapshot>::Owned,
    game: <Game as Snapshot>::Owned,
    /// Hourly nesting of the CPU path in a save of the time when the seasons could run on the GPU,
    /// which nested every unit (until 2026-12-15).
    #[serde(default)]
    cpu_nested: Option<Vec<bool>>,
    /// State of the front end, a text returned to it unchanged.
    #[serde(default)]
    pub frontend: String,
    /// `units` and `network` of the header.
    #[serde(skip)]
    structure: (usize, String),
}

impl SavedCampaign {
    /// Whether the campaign of the save goes on with the economic model: when its setup names it. A save made with the model
    /// before the setup named it holds the state of the model.
    pub(crate) fn economy_model(
        &self,
        setup: &upstream_game::modes::RunSetup,
    ) -> upstream_game::modes::EconomyModel {
        let on = setup.economy.is_on() || crate::actions::saved_economy(&self.campaign);
        upstream_game::modes::EconomyModel::from_on(on)
    }

    /// Puts the state into a campaign built from the same package and tables without simulation.
    pub(crate) fn restore(self, campaign: &mut Campaign, game: &mut Game) -> Result<(), String> {
        let own = (game.package().units(), network_fingerprint(game.package()));
        if own != self.structure {
            return Err(format!(
                "the save was made with {} units, the package has {} or other links between them; \
                 it can only be loaded with the package it was made with",
                self.structure.0, own.0
            ));
        }
        let fail = |e: String| format!("the save does not fit this package: {e}");
        campaign.restore(self.campaign).map_err(fail)?;
        campaign.rebuild_population_path().map_err(fail)?;
        campaign.sync_party_names();
        game.restore(self.game).map_err(fail)?;
        if let (Some(nested), Some(sd)) = (self.cpu_nested, game.basin_mut().subdaily.as_mut()) {
            sd.nested = nested;
        }
        game.restore_weather();
        if let Some(mut l) = game.landscape.take() {
            if let Some(q) = l.quality.as_mut() {
                q.after_restore(game.package());
            }
            game.landscape = Some(l);
        }
        campaign.publish_facts(game);
        Ok(())
    }
}

/// A campaign taken out of the game, ready to be compressed and written (on any thread).
pub struct Packed {
    pub header: SaveHeader,
    state: Vec<u8>,
}

/// What a campaign was loaded from; its saves name it.
#[derive(Clone, Debug, Default)]
pub struct Origin {
    pub package_dir: PathBuf,
    pub region: String,
    pub seed: u64,
    pub package_fingerprint: String,
    pub tables_fingerprint: String,
}

impl Origin {
    /// Takes the fingerprints now: call it when the package is read, because the files can be
    /// exported again while the campaign runs.
    pub fn new(package_dir: &Path, regions_dir: &Path, region: &str, seed: u64) -> Self {
        Self {
            package_dir: package_dir.to_path_buf(),
            region: region.to_string(),
            seed,
            package_fingerprint: package_fingerprint(package_dir),
            tables_fingerprint: crate::flood_cache::tables_fingerprint(regions_dir, region),
        }
    }
}

/// Takes the state of a campaign between two seasons. `label` and `title` are the names of the
/// save and of the catchment, `frontend` the state of the front end (any text).
pub fn pack(
    campaign: &Campaign,
    game: &Game,
    origin: &Origin,
    label: &str,
    title: &str,
    frontend: &str,
) -> Result<Packed, String> {
    let date = game.current_date();
    let state = StateRef {
        campaign: campaign.capture(),
        game: game.capture(),
        frontend,
    };
    let state = rmp_serde::to_vec_named(&state).map_err(|e| format!("cannot save: {e}"))?;
    let header = SaveHeader {
        label: label.to_string(),
        package: folder_name(&origin.package_dir),
        title: title.to_string(),
        region: origin.region.clone(),
        package_fingerprint: origin.package_fingerprint.clone(),
        tables_fingerprint: origin.tables_fingerprint.clone(),
        units: game.package().units(),
        network: network_fingerprint(game.package()),
        version: env!("CARGO_PKG_VERSION").to_string(),
        build: env!("UPSTREAM_SOURCE_FINGERPRINT").to_string(),
        date,
        year: date.map_or(0, Date::season_year),
        season: date.map_or(String::new(), |d| d.season().name().to_string()),
        seasons_played: campaign.state().season,
        planned: campaign.planned_orders(),
        score: campaign.last().map(|_| campaign.state().score.last_total),
        over: campaign.state().status != upstream_game::state::GameStatus::Running,
        compute: "cpu".to_string(),
        compute_label: crate::compute::CPU_LABEL.to_string(),
        seed: origin.seed,
        run: campaign.run().state.setup.clone(),
        run_name: campaign.run().name(),
        saved_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    };
    Ok(Packed { header, state })
}

/// Loads the save at `path` with the package and the tables at hand: header, campaign, game and
/// the state of the front end. Differences that only give a warning are not looked for
/// ([`check`]).
pub fn load(
    path: &Path,
    package_dir: &Path,
    regions_dir: &Path,
    progress: &crate::load_progress::Progress,
) -> Result<(SaveHeader, Campaign, Game, String), String> {
    let (header, mut saved) = read(path)?;
    check(&header, package_dir, regions_dir)?;
    let frontend = std::mem::take(&mut saved.frontend);
    let (campaign, game) = Campaign::resume_run(
        package_dir,
        regions_dir,
        &header.region,
        header.seed,
        &header.run,
        saved,
        progress,
    )?;
    Ok((header, campaign, game, frontend))
}

impl Packed {
    /// The state before compression; two campaigns in the same state have the same bytes.
    pub fn state(&self) -> &[u8] {
        &self.state
    }

    /// The file content.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let fail = |e: &dyn std::fmt::Display| format!("cannot save: {e}");
        let header = rmp_serde::to_vec_named(&self.header).map_err(|e| fail(&e))?;
        let state = zstd::encode_all(self.state.as_slice(), LEVEL).map_err(|e| fail(&e))?;
        let mut out = Vec::with_capacity(header.len() + state.len() + 64);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT.to_le_bytes());
        let header_len = u32::try_from(header.len()).map_err(|e| fail(&e))?;
        out.extend_from_slice(&header_len.to_le_bytes());
        out.extend_from_slice(&header);
        out.extend_from_slice(&(state.len() as u64).to_le_bytes());
        out.extend_from_slice(&state);
        let sum = Sha256::digest(&out);
        out.extend_from_slice(&sum);
        Ok(out)
    }

    /// Writes the save to `path`: first completely into a temporary file beside it, which then
    /// takes its name, so a crash never leaves half a save. Returns the file size, bytes.
    pub fn write(&self, path: &Path) -> Result<u64, String> {
        let bytes = self.encode()?;
        write_atomically(path, &bytes)?;
        Ok(bytes.len() as u64)
    }
}

fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("cannot write {}: {e}", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(fail)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = path.with_file_name(name);
    let written = fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    written.and_then(|()| fs::rename(&tmp, path)).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        fail(e)
    })
}

const DAMAGED: &str = "the file is damaged or incomplete";

/// Reads magic, version and header from the start of a save; returns the header and the length
/// of these parts.
fn parse_header(file: &mut impl Read) -> Result<(SaveHeader, u64), String> {
    let mut fixed = [0u8; 16];
    file.read_exact(&mut fixed)
        .map_err(|_| DAMAGED.to_string())?;
    if &fixed[..8] != MAGIC {
        return Err("this is not a save of Upstream".into());
    }
    let u32_at = |i: usize| u32::from_le_bytes(fixed[i..i + 4].try_into().expect("4 bytes"));
    let version = u32_at(8);
    if version != FORMAT {
        return Err(format!(
            "the save has format {version}, this version of the game reads format {FORMAT}"
        ));
    }
    let length = u32_at(12);
    if length > MAX_HEADER {
        return Err(DAMAGED.into());
    }
    let mut header = vec![0u8; length as usize];
    file.read_exact(&mut header)
        .map_err(|_| DAMAGED.to_string())?;
    let header = rmp_serde::from_slice(&header).map_err(|_| DAMAGED.to_string())?;
    Ok((header, 16 + u64::from(length)))
}

/// The header of a save, without reading its state; a file cut short is refused.
pub fn read_header(path: &Path) -> Result<SaveHeader, String> {
    let open = |e: std::io::Error| format!("cannot read {}: {e}", path.display());
    let mut file = fs::File::open(path).map_err(open)?;
    let size = file.metadata().map_err(open)?.len();
    let (header, start) = parse_header(&mut file)?;
    let mut length = [0u8; 8];
    file.read_exact(&mut length)
        .map_err(|_| DAMAGED.to_string())?;
    let expected = start
        .checked_add(8 + CHECKSUM as u64)
        .and_then(|n| n.checked_add(u64::from_le_bytes(length)));
    if expected != Some(size) {
        return Err(DAMAGED.into());
    }
    Ok(header)
}

/// Reads a save completely and checks it.
pub fn read(path: &Path) -> Result<(SaveHeader, SavedCampaign), String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    decode(&bytes)
}

/// [`read`] for the content of a file.
pub fn decode(bytes: &[u8]) -> Result<(SaveHeader, SavedCampaign), String> {
    // Magic and version first: a save of another version says so, whatever its checksum.
    let (header, start) = parse_header(&mut &bytes[..])?;
    let body = bytes
        .len()
        .checked_sub(CHECKSUM)
        .filter(|n| *n >= start as usize + 8)
        .ok_or(DAMAGED)?;
    if Sha256::digest(&bytes[..body]).as_slice() != &bytes[body..] {
        return Err(DAMAGED.into());
    }
    let state = &bytes[start as usize..body];
    let (length, state) = state.split_at(8);
    if u64::from_le_bytes(length.try_into().expect("8 bytes")) != state.len() as u64 {
        return Err(DAMAGED.into());
    }
    let state = zstd::decode_all(state).map_err(|e| format!("{DAMAGED}: {e}"))?;
    let mut saved: SavedCampaign = rmp_serde::from_slice(&state).map_err(|e| {
        format!("the save was made by another version of the game, which keeps other data: {e}")
    })?;
    saved.structure = (header.units, header.network.clone());
    Ok((header, saved))
}

/// Compares a save with the package in `package_dir` and the tables it would be loaded with.
/// `Err`: it cannot be loaded; `Ok`: what is different (empty: nothing). A package with other
/// units is refused when the state is put in ([`SavedCampaign::restore`]).
pub fn check(
    header: &SaveHeader,
    package_dir: &Path,
    regions_dir: &Path,
) -> Result<Vec<String>, String> {
    let name = folder_name(package_dir);
    if header.package != name {
        return Err(format!(
            "the save belongs to {} ({}), not to {name}",
            header.title, header.package
        ));
    }
    let mut warnings = Vec::new();
    if header.package_fingerprint != package_fingerprint(package_dir) {
        warnings.push(
            "The package has been exported again since the save. Weather and tables may differ \
             from here on."
                .to_string(),
        );
    }
    if header.tables_fingerprint
        != crate::flood_cache::tables_fingerprint(regions_dir, &header.region)
    {
        warnings.push(
            "The rule tables have changed since the save. The campaign goes on with the new rules."
                .to_string(),
        );
    }
    if header.build != env!("UPSTREAM_SOURCE_FINGERPRINT") {
        warnings.push(format!(
            "The save was made by another build of the game (version {}).",
            header.version
        ));
    }
    Ok(warnings)
}

/// Warning when the seasons of the save ran on the GPU (possible until 2026-12-15): the seasons
/// now run on the CPU on every machine.
pub fn path_warning(header: &SaveHeader) -> Option<String> {
    (header.compute == "gpu").then(|| {
        "The save was computed on the GPU, the game now computes the seasons on the CPU. The \
         seasons to come can differ slightly."
            .to_string()
    })
}

fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

fn hex(digest: impl AsRef<[u8]>) -> String {
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 of the units and links of a package: the structure a saved state needs.
pub fn network_fingerprint(package: &Package) -> String {
    let mut h = Sha256::new();
    for r in &package.reaches {
        h.update(format!("{:?};", r.downstream));
    }
    for l in &package.links {
        h.update(format!("{},{};", l.a, l.b));
    }
    hex(h.finalize())
}

/// Files up to this size enter [`package_fingerprint`] whole, of larger ones three blocks.
const WHOLE: u64 = 4 << 20;
const BLOCK: usize = 256 << 10;

/// SHA-256 of the files of a package: names, sizes and contents (of files over 4 MiB, such as the
/// forcing, the start, the middle and the end). Modification times do not count, and neither do
/// `manifest.json` (who exported it) and `cache/`.
pub fn package_fingerprint(dir: &Path) -> String {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(dir).unwrap_or(&path);
            let name = name.to_string_lossy().replace('\\', "/");
            if name == "cache" || name == "manifest.json" {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push((name, path));
            }
        }
    }
    files.sort();
    let mut h = Sha256::new();
    for (name, path) in files {
        let Ok(content) = sample(&path) else {
            continue;
        };
        h.update(format!("{name}:{}\n", hex(content)));
    }
    hex(h.finalize())
}

fn sample(path: &Path) -> std::io::Result<[u8; 32]> {
    use std::io::{Seek, SeekFrom};
    let mut file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    let mut h = Sha256::new();
    h.update(size.to_le_bytes());
    if size <= WHOLE {
        let mut all = Vec::new();
        file.read_to_end(&mut all)?;
        h.update(&all);
    } else {
        let mut block = vec![0u8; BLOCK];
        for start in [0, (size - BLOCK as u64) / 2, size - BLOCK as u64] {
            file.seek(SeekFrom::Start(start))?;
            file.read_exact(&mut block)?;
            h.update(&block);
        }
    }
    Ok(h.finalize().into())
}
