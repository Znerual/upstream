//! Settlements and industrial sites on the map: the tables of the package and the procedural
//! low-poly models.
//!
//! Tables (written by [`crate::sites_export`], optional): `landscape/settlements.csv` and
//! `landscape/industry.csv`. Positions are display cells (x east, z south, one cell is
//! `cell_m` metres); the models stand on the terrain surface of [`Terrain::height_at`].
//!
//! # Models
//!
//! Every model is a flat-shaded triangle list with vertex colours. Parts that the view may
//! recolour (roofs, tank tops, chimney caps) carry vertex alpha [`ACCENT`]; the shader of the
//! front end replaces their colour by the colour of the active view and leaves the rest.
//!
//! - **Settlement**: houses with gable roofs, farm sheds at the edge, apartment blocks in the
//!   dense centre and a church with a tower and a spire. Candidate building sites are a
//!   jittered grid inside the footprint ellipse of the table (axes along the valley), ranked
//!   by distance from the centre. The number of buildings grows with the population of the
//!   year ([`building_count`] of the population), so a growing town fills outwards from its
//!   centre; blocks appear above [`BLOCK_FROM`] persons and get more floors with the
//!   population; the church needs [`CHURCH_FROM`] persons and gets a taller tower.
//! - **Factory**: a yard with a hall, a second shed from size 2, a chimney with a white band,
//!   storage tanks and, where the site discharges, an outflow pipe that follows the ground to
//!   the river. A **plant** (wastewater works) has round clarifier basins instead.
//!
//! Randomness is deterministic: a generator seeded by the id of the site, so the look of a
//! site is the same in every run and, for settlements, nested over the years.
//! Building sizes are in cells and exaggerated against the 250 m cell so that they read at
//! the default zoom; the `scale` argument of the mesh builders shrinks the buildings (not
//! their layout) when the player zooms in.

use std::{fs, path::Path};

use crate::{
    package::Table,
    terrain::{MeshData, Terrain},
};

/// Vertex alpha of recolourable parts.
pub const ACCENT: f32 = 0.5;
/// Exaggeration of the buildings against the 250 m cell: at the default zoom a cell is a few
/// pixels, so a house is about a cell wide to be seen. Settlements and industry separately.
pub const SETTLEMENT_SIZE: f32 = 3.0;
pub const INDUSTRY_SIZE: f32 = 2.0;
/// Smallest spacing of the buildings of a settlement, cells.
pub const MIN_SPACING: f32 = 1.6;
/// Number of buildings of a settlement: `population^BUILDING_EXPONENT / BUILDING_DIVISOR`.
/// Sub-linear, since big towns build up (taller blocks) as well as out: 100 persons give 11
/// buildings, 1,000 give 48, 20,000 give 330.
pub const BUILDING_EXPONENT: f64 = 0.62;
pub const BUILDING_DIVISOR: f64 = 1.5;
/// Upper limit of the buildings of one settlement.
pub const MAX_BUILDINGS: usize = 400;
/// Population from which a settlement has a church.
pub const CHURCH_FROM: f64 = 250.0;
/// Population from which the centre has apartment blocks.
pub const BLOCK_FROM: f64 = 1200.0;

/// Years a closed industrial site stands derelict (grey, roof gaps, no smoke) before it is
/// cleared to a brownfield, and years the brownfield stays on the map before it is gone. Display
/// choices.
pub const DERELICT_YEARS: i32 = 8;
pub const BROWNFIELD_YEARS: i32 = 12;
/// Largest candidate key of a settlement (the normalised radius plus its jitter): the drawn extent
/// of a year admits the candidates up to `extent * KEY_MAX`.
const KEY_MAX: f32 = 1.18;

/// Relative uncertainty (1 sigma) of the household self-supply of a settlement. Wells of
/// households are not metered: the volume is the unconnected population times the use per
/// person, so the map shows it as an estimate (`docs/modules/sites.md`). A display choice of the
/// fog of knowledge, not a calibrated value.
pub const SELF_SUPPLY_REL_SIGMA: f64 = 0.3;

/// A settlement of the table.
#[derive(Clone, Debug, Default)]
pub struct Settlement {
    pub id: String,
    /// Name of the municipality (older tables numbered further settlements, "Name (2)"; the
    /// loader drops the number).
    pub name: String,
    /// Municipality code (empty when the table has none).
    pub municipality: String,
    /// Largest settlement of its municipality (in the last table year): it carries the name
    /// on the map, the others are its hamlets.
    pub main: bool,
    pub unit: usize,
    /// Centre, display cells.
    pub x: f32,
    pub z: f32,
    /// Footprint ellipse: semi-axes in cells and the angle of the major axis from the x axis
    /// towards z, degrees.
    pub major: f32,
    pub minor: f32,
    pub angle_deg: f32,
    /// Population and public water use (m3/d) at the campaign years of the table.
    pub population: Vec<f64>,
    pub demand_m3d: Vec<f64>,
    /// Household self-supply (wells), m3/d, at the table years: the population times the
    /// self-supplied household use per person of its unit (`household_self_supply_m3d` over
    /// `population` of `demand/demand-<year>.csv`); empty without demand tables.
    pub self_supply_m3d: Vec<f64>,
    /// Share of the unit's population connected to the public supply at the table years
    /// (`connected_population / population`); empty without demand tables.
    pub connected_share: Vec<f64>,
    /// Household use per person (public supply and wells), litres per day, at the table
    /// years; empty without demand tables.
    pub household_l_day: Vec<f64>,
    /// Drawn extent at the table years (factor of the footprint semi-axes, 0 to 1; `ext_<year>`
    /// columns, back-cast before the first population epoch); empty: 1 in every year.
    pub extent: Vec<f64>,
}

/// Water use of a settlement in one year. Population, connection and public supply are census
/// and supply statistics; the self-supply from household wells is an estimate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterUse {
    pub population: f64,
    /// Public supply withdrawn for the settlement (households, trade, public industry and
    /// network losses), m3/d.
    pub public_m3d: f64,
    /// Household wells, m3/d (estimate), and its 1-sigma uncertainty.
    pub self_m3d: f64,
    pub self_sigma_m3d: f64,
    /// Connected share of the population, 0 to 1 (`NaN` unknown).
    pub connected_share: f64,
    /// Household use per person, L/day (`NaN` unknown).
    pub household_l_day: f64,
}

impl WaterUse {
    /// Public supply plus household wells, m3/d.
    pub fn total_m3d(&self) -> f64 {
        self.public_m3d + self.self_m3d
    }
}

/// Name without the number older tables gave to further settlements of a municipality:
/// "Lunz am See (2)" gives "Lunz am See".
pub fn base_name(name: &str) -> &str {
    if let Some(stem) = name.strip_suffix(')')
        && let Some((head, number)) = stem.rsplit_once(" (")
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
    {
        return head;
    }
    name
}

/// Name of a works as the player reads it. The wastewater plants of the HydroWASTE register
/// carry the German abbreviation and the register's plant number and district code ("ARA Modling
/// 112 MD", "ARA AV Schwechat 1972 WU"); they read "Wastewater plant Modling", "Wastewater plant
/// Schwechat". Other names stay.
pub fn works_name(name: &str) -> String {
    let Some(rest) = name.strip_prefix("ARA ") else {
        return name.to_string();
    };
    let mut words: Vec<&str> = rest.split(' ').collect();
    // The register suffix: a plant number and a two-letter district code.
    if words.len() >= 3
        && words[words.len() - 1].len() == 2
        && words[words.len() - 1]
            .bytes()
            .all(|b| b.is_ascii_uppercase())
        && words[words.len() - 2].bytes().all(|b| b.is_ascii_digit())
    {
        words.truncate(words.len() - 2);
    }
    // Association prefixes (Abwasserverband, Gemeindeverband, ...).
    while words.len() > 1
        && matches!(
            words[0],
            "AV" | "GV" | "GAV" | "WV" | "RHV" | "Abwasserverband"
        )
    {
        words.remove(0);
    }
    format!("Wastewater plant {}", words.join(" "))
}

/// Marks the largest settlement of every municipality as its main one (largest population in
/// the last table year, the first on ties); settlements without a municipality code are all
/// main.
pub fn mark_main(settlements: &mut [Settlement]) {
    let mut best: std::collections::HashMap<String, (usize, f64)> =
        std::collections::HashMap::new();
    for (i, s) in settlements.iter().enumerate() {
        let last = s.population.last().copied().unwrap_or(0.0);
        if s.municipality.is_empty() || s.municipality == "0" {
            continue;
        }
        let e = best.entry(s.municipality.clone()).or_insert((i, last));
        if last > e.1 {
            *e = (i, last);
        }
    }
    for (i, s) in settlements.iter_mut().enumerate() {
        s.main = s.municipality.is_empty()
            || s.municipality == "0"
            || best.get(&s.municipality).is_some_and(|b| b.0 == i);
    }
}

/// Per unit and table year from `demand/demand-<year>.csv`: self-supply per person (m3/d),
/// connected share and household use per person (L/d). `None` when a table is missing.
#[allow(clippy::type_complexity)]
fn unit_supply(dir: &Path, years: &[i32]) -> Option<Vec<Vec<(f64, f64, f64)>>> {
    let mut out = Vec::new();
    for y in years {
        let text = fs::read_to_string(dir.join(format!("demand/demand-{y}.csv"))).ok()?;
        let t = Table::parse(&text, "demand").ok()?;
        let mut v: Vec<(f64, f64, f64)> = Vec::new();
        for r in 0..t.len() {
            let unit = t.number(r, "unit").ok()? as usize;
            let pop = t.number(r, "population").ok()?;
            let own = t.number(r, "household_self_supply_m3d").ok()?;
            let public = t.number(r, "household_public_m3d").ok()?;
            let connected = t.number(r, "connected_population").ok()?;
            if v.len() <= unit {
                v.resize(unit + 1, (0.0, f64::NAN, f64::NAN));
            }
            if pop > 0.0 {
                v[unit] = (own / pop, connected / pop, (own + public) / pop * 1000.0);
            }
        }
        out.push(v);
    }
    Some(out)
}

/// Kind of an industrial site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Factory,
    Plant,
}

/// An industrial site of the table.
#[derive(Clone, Debug)]
pub struct Industry {
    pub id: String,
    pub kind: Kind,
    pub source: String,
    pub name: String,
    pub unit: usize,
    pub x: f32,
    pub z: f32,
    /// Size class 1 to 3.
    pub size: u8,
    pub area_ha: f64,
    /// Persons served (plants); population equivalent of the reported releases (factories of
    /// the industrial register), 0 for other factories.
    pub load: f64,
    /// Reported direct releases to water of a register facility in `reported_year`, kg per
    /// year: BOD (from COD or TOC), nitrogen, phosphorus, chloride. `None` without a report.
    pub reported_kg: Option<[f64; 4]>,
    pub reported_year: i32,
    /// The reported value is carried over from other years (back-cast rules of
    /// `quality::industry`).
    pub reported_estimated: bool,
    /// Years the site stands (0: no limit).
    pub year_from: i32,
    pub year_to: i32,
    /// Discharge point (cells) and its unit.
    pub outflow: Option<([f32; 2], usize)>,
    /// Sector of a works of the region's history table (steel, paper, mine, power, ...); empty
    /// for the land-cover sites.
    pub sector: String,
    /// Size class steps `(from year, class)`; empty: `size` in every year.
    pub sizes: Vec<(i32, u8)>,
    /// Reference of the dates (URLs, " | " separated), empty when none.
    pub reference: String,
    /// Kind of the dates: "record", "survey", "built" (GHSL built-up epochs, sites abroad),
    /// "estimated" or empty (no dates).
    pub dates: String,
}

/// State of an industrial site in a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteState {
    /// Not yet built.
    Planned,
    Active,
    /// Closed less than [`DERELICT_YEARS`] ago: standing, grey, with roof gaps.
    Derelict,
    /// Cleared, a bare yard with rubble, for [`BROWNFIELD_YEARS`] more years.
    Brownfield,
    /// Gone from the map.
    Gone,
}

impl SiteState {
    /// Name for the front end.
    pub fn name(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Active => "active",
            Self::Derelict => "derelict",
            Self::Brownfield => "brownfield",
            Self::Gone => "gone",
        }
    }
}

impl Industry {
    /// Whether the site stands in `year`.
    pub fn active(&self, year: i32) -> bool {
        (self.year_from == 0 || year >= self.year_from)
            && (self.year_to == 0 || year < self.year_to)
    }

    /// State in `year`: planned before `year_from`, active, then derelict and brownfield for
    /// [`DERELICT_YEARS`] and [`BROWNFIELD_YEARS`] after `year_to`, then gone.
    pub fn state(&self, year: i32) -> SiteState {
        if self.year_from != 0 && year < self.year_from {
            return SiteState::Planned;
        }
        if self.active(year) {
            return SiteState::Active;
        }
        let since = year - self.year_to;
        if since < DERELICT_YEARS {
            SiteState::Derelict
        } else if since < DERELICT_YEARS + BROWNFIELD_YEARS {
            SiteState::Brownfield
        } else {
            SiteState::Gone
        }
    }

    /// Size class in `year`: the last step not after it (the first step before all of them),
    /// `size` without steps.
    pub fn size_at(&self, year: i32) -> u8 {
        let Some(first) = self.sizes.first() else {
            return self.size;
        };
        self.sizes
            .iter()
            .rev()
            .find(|s| s.0 <= year)
            .unwrap_or(first)
            .1
            .clamp(1, 3)
    }
}

/// The settlements and industrial sites of a package.
#[derive(Clone, Debug, Default)]
pub struct Sites {
    pub years: Vec<i32>,
    pub settlements: Vec<Settlement>,
    pub industry: Vec<Industry>,
}

fn field(t: &Table, r: usize, name: &str) -> Result<f64, String> {
    t.number(r, name)
}

impl Sites {
    /// Loads `landscape/settlements.csv` and `industry.csv` of the package in `dir`; a missing
    /// file gives an empty layer.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut sites = Self::default();
        let path = dir.join("landscape/settlements.csv");
        if let Ok(text) = fs::read_to_string(&path) {
            let t = Table::parse(&text, "settlements.csv")?;
            let mut years: Vec<i32> = t
                .header()
                .iter()
                .filter_map(|h| h.strip_prefix("pop_")?.parse().ok())
                .collect();
            years.sort_unstable();
            for r in 0..t.len() {
                let pick = |prefix: &str| -> Result<Vec<f64>, String> {
                    years
                        .iter()
                        .map(|y| field(&t, r, &format!("{prefix}_{y}")))
                        .collect()
                };
                sites.settlements.push(Settlement {
                    id: format!("settlement-{}", t.cell(r, t.column("id")?)),
                    name: base_name(t.cell(r, t.column("name")?)).to_string(),
                    municipality: t
                        .column("municipality")
                        .map(|c| t.cell(r, c).to_string())
                        .unwrap_or_default(),
                    main: true,
                    unit: field(&t, r, "unit")? as usize,
                    x: field(&t, r, "x")? as f32,
                    z: field(&t, r, "z")? as f32,
                    major: field(&t, r, "major_cells")? as f32,
                    minor: field(&t, r, "minor_cells")? as f32,
                    angle_deg: field(&t, r, "angle_deg")? as f32,
                    population: pick("pop")?,
                    demand_m3d: pick("demand")?,
                    // Optional drawn extent (absent in older packages: 1).
                    extent: years
                        .iter()
                        .map(|y| {
                            t.column(&format!("ext_{y}"))
                                .ok()
                                .and_then(|c| t.cell(r, c).parse::<f64>().ok())
                        })
                        .collect::<Option<Vec<f64>>>()
                        .unwrap_or_default(),
                    ..Settlement::default()
                });
            }
            mark_main(&mut sites.settlements);
            if let Some(supply) = unit_supply(dir, &years) {
                for s in &mut sites.settlements {
                    let at = |i: usize| supply[i].get(s.unit).copied();
                    s.self_supply_m3d = (0..years.len())
                        .map(|i| s.population[i] * at(i).map_or(0.0, |v| v.0))
                        .collect();
                    s.connected_share = (0..years.len())
                        .map(|i| at(i).map_or(f64::NAN, |v| v.1))
                        .collect();
                    s.household_l_day = (0..years.len())
                        .map(|i| at(i).map_or(f64::NAN, |v| v.2))
                        .collect();
                }
            }
            sites.years = years;
        }
        let path = dir.join("landscape/industry.csv");
        if let Ok(text) = fs::read_to_string(&path) {
            let t = Table::parse(&text, "industry.csv")?;
            let oc = t.column("out_x")?;
            for r in 0..t.len() {
                let outflow = match (
                    t.cell(r, oc).parse::<f32>(),
                    t.cell(r, t.column("out_z")?).parse::<f32>(),
                ) {
                    (Ok(x), Ok(z)) => Some((
                        [x, z],
                        t.cell(r, t.column("out_unit")?)
                            .parse::<usize>()
                            .map_err(|e| format!("industry.csv out_unit: {e}"))?,
                    )),
                    _ => None,
                };
                // Optional columns of the reported releases (absent in older packages).
                let reported = ["bod_kg", "n_kg", "p_kg", "cl_kg"]
                    .iter()
                    .map(|n| {
                        t.column(n)
                            .ok()
                            .and_then(|c| t.cell(r, c).parse::<f64>().ok())
                    })
                    .collect::<Option<Vec<f64>>>()
                    .map(|v| [v[0], v[1], v[2], v[3]]);
                let opt = |n: &str| t.column(n).ok().map(|c| t.cell(r, c)).unwrap_or("");
                sites.industry.push(Industry {
                    id: t.cell(r, t.column("id")?).to_string(),
                    kind: match t.cell(r, t.column("kind")?) {
                        "plant" => Kind::Plant,
                        _ => Kind::Factory,
                    },
                    source: t.cell(r, t.column("source")?).to_string(),
                    name: works_name(t.cell(r, t.column("name")?)),
                    unit: field(&t, r, "unit")? as usize,
                    x: field(&t, r, "x")? as f32,
                    z: field(&t, r, "z")? as f32,
                    size: field(&t, r, "size")? as u8,
                    area_ha: field(&t, r, "area_ha")?,
                    load: field(&t, r, "load")?,
                    reported_kg: reported,
                    reported_year: opt("load_year").parse().unwrap_or(0),
                    reported_estimated: opt("estimated") == "1",
                    year_from: field(&t, r, "year_from")? as i32,
                    year_to: field(&t, r, "year_to")? as i32,
                    outflow,
                    sector: opt("sector").to_string(),
                    sizes: crate::sites_history::parse_sizes(opt("sizes")).unwrap_or_default(),
                    reference: opt("ref").to_string(),
                    dates: opt("dates").to_string(),
                });
            }
        }
        Ok(sites)
    }
}

impl Settlement {
    /// Population and water use in `year`: linear between the table years, constant outside.
    pub fn at_year(&self, years: &[i32], year: i32) -> (f64, f64) {
        let blend = |v: &[f64]| -> f64 {
            let pts: Vec<(f64, f64)> = years
                .iter()
                .zip(v)
                .map(|(&y, &p)| (f64::from(y), p))
                .collect();
            upstream_sim::population::interpolate(&pts, f64::from(year)).unwrap_or(0.0)
        };
        (blend(&self.population), blend(&self.demand_m3d))
    }

    /// Water use in `year`, split into public supply and household wells (linear between the
    /// table years, constant outside).
    pub fn water_at(&self, years: &[i32], year: i32) -> WaterUse {
        let blend = |v: &[f64]| -> f64 {
            if v.len() != years.len() {
                return f64::NAN;
            }
            let pts: Vec<(f64, f64)> = years
                .iter()
                .zip(v)
                .filter(|(_, p)| p.is_finite())
                .map(|(&y, &p)| (f64::from(y), p))
                .collect();
            upstream_sim::population::interpolate(&pts, f64::from(year)).unwrap_or(f64::NAN)
        };
        let (population, public_m3d) = self.at_year(years, year);
        let own = blend(&self.self_supply_m3d);
        let self_m3d = if own.is_finite() { own.max(0.0) } else { 0.0 };
        WaterUse {
            population,
            public_m3d,
            self_m3d,
            self_sigma_m3d: SELF_SUPPLY_REL_SIGMA * self_m3d,
            connected_share: blend(&self.connected_share),
            household_l_day: blend(&self.household_l_day),
        }
    }

    /// Drawn extent in `year` (factor of the footprint semi-axes): linear between the table
    /// years, constant outside, 1 without extent columns.
    pub fn extent_at(&self, years: &[i32], year: i32) -> f64 {
        if self.extent.len() != years.len() || years.is_empty() {
            return 1.0;
        }
        let pts: Vec<(f64, f64)> = years
            .iter()
            .zip(&self.extent)
            .map(|(&y, &e)| (f64::from(y), e))
            .collect();
        upstream_sim::population::interpolate(&pts, f64::from(year))
            .unwrap_or(1.0)
            .clamp(0.0, 1.0)
    }

    /// Largest population of the table.
    pub fn max_population(&self) -> f64 {
        self.population.iter().copied().fold(0.0, f64::max)
    }
}

// ---------------------------------------------------------------------------------------------
// Random numbers and the mesh builder.

/// SplitMix64.
struct Rng(u64);

impl Rng {
    /// Seeded by a site id and a salt (FNV-1a of the id).
    fn new(id: &str, salt: u64) -> Self {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in id.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        Self(h ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in [lo, hi).
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }
}

type V3 = [f32; 3];
type Col = [f32; 4];

fn rgb(r: f32, g: f32, b: f32) -> Col {
    [r, g, b, 1.0]
}

fn accent(c: Col) -> Col {
    [c[0], c[1], c[2], ACCENT]
}

/// Palette of the models: the terrain's earthy tones, warm walls and terracotta roofs for
/// towns, cool grey halls and brick chimneys for industry.
mod palette {
    use super::{Col, rgb};

    pub fn wall(variant: f32) -> Col {
        let t = variant.clamp(0.0, 1.0);
        rgb(0.96 - 0.05 * t, 0.93 - 0.05 * t, 0.86 - 0.05 * t)
    }
    pub fn roof(variant: f32) -> Col {
        let t = variant.clamp(0.0, 1.0);
        rgb(0.82 - 0.10 * t, 0.46 + 0.05 * t, 0.34 + 0.03 * t)
    }
    pub const BLOCK_WALL: [f32; 3] = [0.83, 0.84, 0.86];
    pub const BLOCK_ROOF: [f32; 3] = [0.45, 0.48, 0.54];
    pub const CHURCH_WALL: [f32; 3] = [0.97, 0.95, 0.90];
    pub const SPIRE: [f32; 3] = [0.44, 0.48, 0.56];
    pub const SHED_WALL: [f32; 3] = [0.78, 0.66, 0.50];
    pub const SHED_ROOF: [f32; 3] = [0.58, 0.48, 0.40];
    pub const HALL_WALL: [f32; 3] = [0.68, 0.72, 0.78];
    pub const HALL_ROOF: [f32; 3] = [0.50, 0.55, 0.62];
    pub const YARD: [f32; 3] = [0.66, 0.67, 0.67];
    pub const BRICK: [f32; 3] = [0.62, 0.31, 0.26];
    pub const BAND: [f32; 3] = [0.95, 0.94, 0.92];
    pub const TANK: [f32; 3] = [0.86, 0.88, 0.90];
    pub const WATER: [f32; 3] = [0.40, 0.58, 0.70];
    pub const PIPE: [f32; 3] = [0.34, 0.38, 0.44];
    pub const SMOKE: [f32; 3] = [0.90, 0.90, 0.89];
    pub const COOLING: [f32; 3] = [0.80, 0.80, 0.78];
    pub const HEAP: [f32; 3] = [0.38, 0.35, 0.33];
    pub const HEADFRAME: [f32; 3] = [0.42, 0.30, 0.26];
    /// Derelict walls, roofs and the dark inside seen through the roof gaps.
    pub const RUIN_WALL: [f32; 3] = [0.58, 0.57, 0.55];
    pub const RUIN_ROOF: [f32; 3] = [0.44, 0.43, 0.42];
    pub const RUIN_INSIDE: [f32; 3] = [0.20, 0.19, 0.19];
    pub const RUST: [f32; 3] = [0.56, 0.38, 0.28];
    /// Brownfield: a weedy yard and rubble.
    pub const WEEDS: [f32; 3] = [0.55, 0.58, 0.47];
    pub const RUBBLE: [f32; 3] = [0.60, 0.55, 0.50];
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Unit normal of the triangle for Godot's clockwise front faces (as in `terrain.rs`).
fn normal_of(a: V3, b: V3, c: V3) -> V3 {
    let (u, v) = (sub(c, a), sub(b, a));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = dot(n, n).sqrt().max(1e-12);
    [n[0] / len, n[1] / len, n[2] / len]
}

/// Triangle list builder in coordinates relative to an anchor `(ax, az)`; solids are convex and
/// every face is oriented away from an interior point.
/// Every vertex carries the tag of the part being built in its UV: `x` the order of the building
/// (settlements: the candidate index, so the buildings that appear when a town grows are those
/// at or above the previous count; industry: 0), `y` the ground height under it. The shader
/// grows new parts out of the ground with them.
struct Builder {
    mesh: MeshData,
    ax: f32,
    az: f32,
    tag: [f32; 2],
}

impl Builder {
    fn new(ax: f32, az: f32) -> Self {
        Self {
            mesh: MeshData::default(),
            ax,
            az,
            tag: [0.0, 0.0],
        }
    }

    /// Point of the mesh from world `(x, y, z)`.
    fn p(&self, x: f32, y: f32, z: f32) -> V3 {
        [x - self.ax, y, z - self.az]
    }

    fn tri(&mut self, a: V3, b: V3, c: V3, col: Col, inside: V3) {
        let mut n = normal_of(a, b, c);
        let centre = [
            (a[0] + b[0] + c[0]) / 3.0,
            (a[1] + b[1] + c[1]) / 3.0,
            (a[2] + b[2] + c[2]) / 3.0,
        ];
        let (b, c) = if dot(n, sub(centre, inside)) < 0.0 {
            n = normal_of(a, c, b);
            (c, b)
        } else {
            (b, c)
        };
        for v in [a, b, c] {
            self.mesh.positions.push(v);
            self.mesh.normals.push(n);
            self.mesh.colors.push(col);
            self.mesh.uvs.push(self.tag);
        }
    }

    fn quad(&mut self, a: V3, b: V3, c: V3, d: V3, col: Col, inside: V3) {
        self.tri(a, b, c, col, inside);
        self.tri(a, c, d, col, inside);
    }

    /// Box with a gable or flat roof. `(x, z)` centre, `w` x `d` local size (x, z) turned by
    /// `yaw`, from `y_low` (lowest ground under it) to the eaves at `y_eave`; `ridge` is the
    /// roof height above the eaves along the local z axis (0: flat roof, roof colour on top).
    #[allow(clippy::too_many_arguments)]
    fn house(
        &mut self,
        (x, z): (f32, f32),
        (w, d): (f32, f32),
        yaw: f32,
        (y_low, y_eave): (f32, f32),
        ridge: f32,
        wall: Col,
        roof: Col,
    ) {
        let (s, c) = yaw.sin_cos();
        let (ox, oz) = (self.ax, self.az);
        let at =
            move |lx: f32, lz: f32, y: f32| [x + lx * c + lz * s - ox, y, z - lx * s + lz * c - oz];
        let inside = self.p(x, (y_low + y_eave) / 2.0, z);
        let (hw, hd) = (w / 2.0, d / 2.0);
        let corners = [(-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)];
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            self.quad(
                at(a.0, a.1, y_low),
                at(b.0, b.1, y_low),
                at(b.0, b.1, y_eave),
                at(a.0, a.1, y_eave),
                wall,
                inside,
            );
        }
        if ridge <= 0.0 {
            self.quad(
                at(-hw, -hd, y_eave),
                at(hw, -hd, y_eave),
                at(hw, hd, y_eave),
                at(-hw, hd, y_eave),
                roof,
                inside,
            );
            return;
        }
        let top = y_eave + ridge;
        let inside = self.p(x, y_eave + ridge * 0.3, z);
        self.quad(
            at(-hw, -hd, y_eave),
            at(-hw, hd, y_eave),
            at(0.0, hd, top),
            at(0.0, -hd, top),
            roof,
            inside,
        );
        self.quad(
            at(hw, -hd, y_eave),
            at(hw, hd, y_eave),
            at(0.0, hd, top),
            at(0.0, -hd, top),
            roof,
            inside,
        );
        self.tri(
            at(-hw, -hd, y_eave),
            at(hw, -hd, y_eave),
            at(0.0, -hd, top),
            wall,
            inside,
        );
        self.tri(
            at(-hw, hd, y_eave),
            at(hw, hd, y_eave),
            at(0.0, hd, top),
            wall,
            inside,
        );
    }

    /// Vertical cylinder with a flat top (`top` colour) from `y0` to `y1`.
    fn cylinder(
        &mut self,
        (x, z): (f32, f32),
        r: f32,
        (y0, y1): (f32, f32),
        sides: usize,
        side: Col,
        top: Col,
    ) {
        self.frustum((x, z), (r, r), (y0, y1), sides, side, top);
    }

    /// Vertical frustum with radius `r0` at `y0` and `r1` at the flat top `y1`.
    fn frustum(
        &mut self,
        (x, z): (f32, f32),
        (r0, r1): (f32, f32),
        (y0, y1): (f32, f32),
        sides: usize,
        side: Col,
        top: Col,
    ) {
        let inside = self.p(x, (y0 + y1) / 2.0, z);
        let ring = |k: usize, r: f32| {
            let a = std::f32::consts::TAU * k as f32 / sides as f32;
            (x + r * a.cos(), z + r * a.sin())
        };
        for k in 0..sides {
            let (a0, b0) = (ring(k, r0), ring(k + 1, r0));
            let (a1, b1) = (ring(k, r1), ring(k + 1, r1));
            self.quad(
                self.p(a0.0, y0, a0.1),
                self.p(b0.0, y0, b0.1),
                self.p(b1.0, y1, b1.1),
                self.p(a1.0, y1, a1.1),
                side,
                inside,
            );
            self.tri(
                self.p(x, y1, z),
                self.p(a1.0, y1, a1.1),
                self.p(b1.0, y1, b1.1),
                top,
                inside,
            );
        }
    }

    /// Cone or pyramid (`sides` 4) from the base ring at `y0` to the apex at `y1`.
    fn cone(
        &mut self,
        (x, z): (f32, f32),
        r: f32,
        (y0, y1): (f32, f32),
        sides: usize,
        col: Col,
        rotation: f32,
    ) {
        let inside = self.p(x, y0 + (y1 - y0) * 0.25, z);
        for k in 0..sides {
            let ang = |k: usize| rotation + std::f32::consts::TAU * k as f32 / sides as f32;
            let (a, b) = (ang(k), ang(k + 1));
            self.tri(
                self.p(x + r * a.cos(), y0, z + r * a.sin()),
                self.p(x + r * b.cos(), y0, z + r * b.sin()),
                self.p(x, y1, z),
                col,
                inside,
            );
        }
    }

    fn finish(self) -> MeshData {
        self.mesh
    }
}

/// Lowest and highest ground under the footprint of a box (centre, size, yaw).
fn ground_range(t: &Terrain, (x, z): (f32, f32), (w, d): (f32, f32), yaw: f32) -> (f32, f32) {
    let (s, c) = yaw.sin_cos();
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for (lx, lz) in [
        (-0.5, -0.5),
        (0.5, -0.5),
        (0.5, 0.5),
        (-0.5, 0.5),
        (0.0, 0.0),
    ] {
        let (u, v) = (lx * w, lz * d);
        let h = t.height_at(x + u * c + v * s, z - u * s + v * c);
        lo = lo.min(h);
        hi = hi.max(h);
    }
    (lo - 0.03, hi)
}

// ---------------------------------------------------------------------------------------------
// Settlements.

/// Number of buildings of a settlement with `population` persons.
pub fn building_count(population: f64) -> usize {
    ((population.max(0.0).powf(BUILDING_EXPONENT) / BUILDING_DIVISOR).round() as usize)
        .clamp(1, MAX_BUILDINGS)
}

/// Candidate sites of the buildings of a settlement, ranked from the centre outwards:
/// `(x, z, rank fraction 0..1, key)` in display cells, the key the normalised radius in the
/// footprint plus a jitter (0 to [`KEY_MAX`]), by which the drawn extent of a year admits them.
/// Depends only on the table row, so the ranking is the same in every year.
fn candidate_sites(
    s: &Settlement,
    rng: &mut Rng,
    avoid: &[(f32, f32, f32)],
) -> Vec<(f32, f32, f32, f32)> {
    let (a, b) = (s.major.max(0.7) * 1.2, s.minor.max(0.5) * 1.2);
    let area = std::f32::consts::PI * a * b;
    let reference = building_count(s.max_population()) as f32;
    let spacing = (area / (reference * 1.15)).sqrt().clamp(MIN_SPACING, 2.6);
    let (sin, cos) = s.angle_deg.to_radians().sin_cos();
    let (nu, nv) = (
        (a / spacing).ceil() as i32 + 1,
        (b / spacing).ceil() as i32 + 1,
    );
    let mut out: Vec<(f32, f32, f32)> = Vec::new();
    for iu in -nu..=nu {
        for iv in -nv..=nv {
            let u = (iu as f32 + rng.range(-0.3, 0.3)) * spacing;
            let v = (iv as f32 + rng.range(-0.3, 0.3)) * spacing;
            let r = ((u / a).powi(2) + (v / b).powi(2)).sqrt();
            let key = r + rng.range(0.0, 0.18);
            let (px, pz) = (s.x + u * cos - v * sin, s.z + u * sin + v * cos);
            let blocked = avoid
                .iter()
                .any(|&(ax, az, r)| (px - ax).hypot(pz - az) < r);
            if r <= 1.0 && !blocked {
                out.push((s.x + u * cos - v * sin, s.z + u * sin + v * cos, key));
            }
        }
    }
    // Industrial sites can cover a whole small town on a coarse display grid (a country package,
    // 1 km cells): it keeps one building at its centre.
    if out.is_empty() {
        out.push((s.x, s.z, 0.0));
    }
    out.sort_by(|p, q| p.2.total_cmp(&q.2));
    // Candidate 0 is the one closest to the centre: move it to the centre unless an industrial
    // site stands there.
    let centre_free = !avoid
        .iter()
        .any(|&(ax, az, r)| (s.x - ax).hypot(s.z - az) < r);
    if let Some(first) = out.first_mut().filter(|_| centre_free) {
        *first = (s.x, s.z, 0.0);
    }
    let n = out.len().max(1) as f32;
    out.iter()
        .enumerate()
        .map(|(k, c)| (c.0, c.1, k as f32 / n, c.2))
        .collect()
}

/// Mesh of a settlement with `population` persons: vertices relative to `(s.x, s.z)` in x and z,
/// world height in y. `scale` multiplies the building sizes (1 at the default zoom); no building
/// stands within `r` of an `(x, z, r)` of `avoid` (the industrial sites).
pub fn settlement_mesh(
    s: &Settlement,
    population: f64,
    scale: f32,
    t: &Terrain,
    avoid: &[(f32, f32, f32)],
) -> MeshData {
    settlement_mesh_at(s, population, 1.0, scale, t, avoid)
}

/// Buildings of a settlement with `population` persons inside the drawn `extent` (factor of
/// the footprint semi-axes): the candidates admitted by the extent, in their order, at most
/// [`building_count`] of the population; when the population wants more buildings than the
/// extent holds, the houses get taller (a compact old town). Returns the number drawn and the
/// storey factor.
pub fn settlement_buildings(s: &Settlement, population: f64, extent: f64) -> (usize, f32) {
    let mut rng = Rng::new(&s.id, 1);
    // No avoidance here: the count is the same up to the yards, which only remove candidates.
    let candidates = candidate_sites(s, &mut rng, &[]);
    building_fit(&candidates, population, extent)
}

fn building_fit(candidates: &[(f32, f32, f32, f32)], population: f64, extent: f64) -> (usize, f32) {
    let limit = extent.clamp(0.0, 1.0) as f32 * KEY_MAX + 1e-6;
    let admitted = candidates
        .iter()
        .take_while(|c| c.3 <= limit)
        .count()
        .max(1)
        .min(candidates.len());
    let wanted = building_count(population);
    let n = wanted.min(admitted);
    let crowd = ((wanted as f32 / n.max(1) as f32).sqrt()).clamp(1.0, 1.6);
    (n, crowd)
}

/// [`settlement_mesh`] inside the drawn `extent` of the year (see [`settlement_buildings`]).
/// Every vertex carries the index of its building in `UV.x` and its ground height in `UV.y`, so
/// the buildings added since an earlier year (index at or above its count) can grow in.
pub fn settlement_mesh_at(
    s: &Settlement,
    population: f64,
    extent: f64,
    scale: f32,
    t: &Terrain,
    avoid: &[(f32, f32, f32)],
) -> MeshData {
    let scale = scale * SETTLEMENT_SIZE;
    let mut rng = Rng::new(&s.id, 1);
    let candidates = candidate_sites(s, &mut rng, avoid);
    let (n, crowd) = building_fit(&candidates, population, extent);
    let mut b = Builder::new(s.x, s.z);
    let along = s.angle_deg.to_radians();
    // Densest settlements get blocks near the centre.
    let block_share = if population >= BLOCK_FROM {
        ((population - BLOCK_FROM) / 20_000.0).clamp(0.08, 0.4) as f32
    } else {
        0.0
    };
    let floors_extra = (population / 6000.0).floor().min(4.0) as f32;
    for (k, &(x, z, rank, _)) in candidates.iter().take(n).enumerate() {
        // The same number of random draws per candidate, whatever its type.
        let (r1, r2, r3, r4, r5) = (rng.f(), rng.f(), rng.f(), rng.f(), rng.f());
        b.tag = [k as f32, t.height_at(x, z) - 0.05];
        let yaw = along
            + (r1 - 0.5) * 0.5
            + if r2 < 0.2 {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
        let unit = 0.5 * scale;
        if k == 0 && population >= CHURCH_FROM {
            // Church: nave, tower, spire.
            let nave = (1.1 * unit, 0.6 * unit);
            let (lo, hi) = ground_range(t, (x, z), (1.3 * unit, 0.9 * unit), yaw);
            let wall = rgb(
                palette::CHURCH_WALL[0],
                palette::CHURCH_WALL[1],
                palette::CHURCH_WALL[2],
            );
            let slate = rgb(palette::SPIRE[0], palette::SPIRE[1], palette::SPIRE[2]);
            b.house(
                (x, z),
                (nave.1, nave.0),
                yaw,
                (lo, hi + 0.22 * scale),
                0.14 * scale,
                wall,
                slate,
            );
            let tower_h =
                (0.75 + 0.1 * floors_extra + 0.1 * (population / 3000.0).min(3.0) as f32) * scale;
            let (sin, cos) = yaw.sin_cos();
            let (tx, tz) = (x + 0.62 * unit * sin, z + 0.62 * unit * cos);
            let (lo2, hi2) = ground_range(t, (tx, tz), (0.36 * unit, 0.36 * unit), yaw);
            b.house(
                (tx, tz),
                (0.36 * unit, 0.36 * unit),
                yaw,
                (lo2, hi2 + tower_h),
                0.0,
                wall,
                wall,
            );
            b.cone(
                (tx, tz),
                0.30 * unit,
                (hi2 + tower_h, hi2 + tower_h + 0.42 * scale),
                4,
                slate,
                yaw + 0.785,
            );
            continue;
        }
        let in_core = rank < 0.45;
        if rank < block_share + 0.05 && in_core && k > 0 && population >= BLOCK_FROM && r3 < 0.7 {
            // Apartment block: long box, flat roof, several floors.
            let (w, d) = (0.8 * unit * (0.9 + 0.3 * r4), 1.7 * unit * (0.9 + 0.3 * r5));
            let (lo, hi) = ground_range(t, (x, z), (w, d), yaw);
            let floors = 3.0 + floors_extra + (r4 * 2.0).floor();
            b.house(
                (x, z),
                (w, d),
                yaw,
                (lo, hi + 0.12 * scale * floors),
                0.0,
                rgb(
                    palette::BLOCK_WALL[0],
                    palette::BLOCK_WALL[1],
                    palette::BLOCK_WALL[2],
                ),
                accent(rgb(
                    palette::BLOCK_ROOF[0],
                    palette::BLOCK_ROOF[1],
                    palette::BLOCK_ROOF[2],
                )),
            );
        } else if rank > 0.7 && r3 < 0.25 {
            // Farm shed at the edge.
            let (w, d) = (0.9 * unit * (0.9 + 0.3 * r4), 1.4 * unit * (0.9 + 0.3 * r5));
            let (lo, hi) = ground_range(t, (x, z), (w, d), yaw);
            b.house(
                (x, z),
                (w, d),
                yaw,
                (lo, hi + 0.1 * scale),
                0.12 * scale,
                rgb(
                    palette::SHED_WALL[0],
                    palette::SHED_WALL[1],
                    palette::SHED_WALL[2],
                ),
                rgb(
                    palette::SHED_ROOF[0],
                    palette::SHED_ROOF[1],
                    palette::SHED_ROOF[2],
                ),
            );
        } else {
            let (w, d) = (
                0.62 * unit * (0.85 + 0.35 * r4),
                0.95 * unit * (0.85 + 0.35 * r5),
            );
            let (lo, hi) = ground_range(t, (x, z), (w, d), yaw);
            let storeys = crowd
                * if in_core && population >= 600.0 && r3 > 0.6 {
                    1.4
                } else {
                    1.0
                };
            b.house(
                (x, z),
                (w, d),
                yaw,
                (lo, hi + 0.15 * scale * storeys),
                0.13 * scale,
                palette::wall(r4),
                accent(palette::roof(r5)),
            );
        }
    }
    b.finish()
}

// ---------------------------------------------------------------------------------------------
// Industrial sites.

/// Position of the model of an industrial site: the table position, moved away from the
/// discharge point if that lies inside the yard, so that the pipe has a length.
pub fn industry_anchor(site: &Industry) -> (f32, f32) {
    let Some((out, _)) = site.outflow else {
        return (site.x, site.z);
    };
    let half = yard_size(site).0 / 2.0 + 0.25;
    let (dx, dz) = (site.x - out[0], site.z - out[1]);
    let dist = dx.hypot(dz);
    if dist >= half {
        return (site.x, site.z);
    }
    let (ux, uz) = if dist > 1e-3 {
        (dx / dist, dz / dist)
    } else {
        (0.0, -1.0)
    };
    (out[0] + ux * half, out[1] + uz * half)
}

impl Sites {
    /// Disks (x, z, radius in cells) that the buildings of settlements keep free: the yards of
    /// the industrial sites.
    pub fn industry_disks(&self) -> Vec<(f32, f32, f32)> {
        self.industry
            .iter()
            .map(|i| {
                let (x, z) = industry_anchor(i);
                let (w, d) = yard_size(i);
                (x, z, 0.5 * (w * w + d * d).sqrt() + 0.5)
            })
            .collect()
    }
}

/// Radius of the yard of a site in cells as drawn at scale 1 (with the exaggeration of the
/// models); the map darkens the view colour under it when the site is emphasised.
pub fn yard_radius(site: &Industry) -> f32 {
    let (w, d) = yard_size(site);
    0.5 * w.hypot(d) * INDUSTRY_SIZE
}

/// Yard size (x, z) in cells of a site (before the exaggeration of the models).
fn yard_size(site: &Industry) -> (f32, f32) {
    let k = f32::from(site.size.clamp(1, 3));
    match site.kind {
        Kind::Factory => (1.5 + 0.35 * k, 1.1 + 0.25 * k),
        Kind::Plant => (1.1 + 0.2 * k, 0.9 + 0.15 * k),
    }
}

/// Mesh of an industrial site: vertices relative to its anchor ([`industry_anchor`]) in x and
/// z, world height in y.
pub fn industry_mesh(site: &Industry, scale: f32, t: &Terrain) -> MeshData {
    industry_mesh_in(site, site.size, SiteState::Active, scale, t)
}

/// Mesh of an industrial site in `year`: its size class and state then ([`Industry::size_at`],
/// [`Industry::state`]). Active factories smoke; a derelict site is grey with gaps in its hall
/// roofs, no smoke and no outflow; a brownfield is a weedy yard with rubble heaps; a planned or
/// gone site has no mesh. Works of the history table get the buildings of their sector (a mine
/// a headframe and a spoil heap, a power station cooling towers or a second chimney). Every vertex
/// carries `UV = (0, ground height)` for the grow-in of a new site.
pub fn industry_mesh_at(site: &Industry, year: i32, scale: f32, t: &Terrain) -> MeshData {
    match site.state(year) {
        SiteState::Planned | SiteState::Gone => MeshData::default(),
        state => industry_mesh_in(site, site.size_at(year), state, scale, t),
    }
}

fn industry_mesh_in(
    site: &Industry,
    size: u8,
    state: SiteState,
    scale: f32,
    t: &Terrain,
) -> MeshData {
    let scale = scale * INDUSTRY_SIZE;
    let (ax, az) = industry_anchor(site);
    let mut rng = Rng::new(&site.id, 2);
    let mut b = Builder::new(ax, az);
    let k = f32::from(size.clamp(1, 3));
    let yaw = rng.range(-0.35, 0.35);
    let (yw, yd) = yard_size(site);
    let (sin, cos) = yaw.sin_cos();
    let at = |lx: f32, lz: f32| (ax + lx * cos + lz * sin, az - lx * sin + lz * cos);
    let (lo, hi) = ground_range(t, (ax, az), (yw, yd), yaw);
    b.tag = [0.0, lo];
    let yard = hi + 0.03;
    let col = |c: [f32; 3]| rgb(c[0], c[1], c[2]);
    let ruin = state == SiteState::Derelict;
    if state == SiteState::Brownfield {
        // Cleared: a weedy yard, rubble heaps and the stump of the chimney.
        let weeds = col(palette::WEEDS);
        b.house((ax, az), (yw, yd), yaw, (lo, yard), 0.0, weeds, weeds);
        let rubble = col(palette::RUBBLE);
        for i in 0..(2 + size as usize) {
            let c = at(rng.range(-0.35, 0.35) * yw, rng.range(-0.35, 0.35) * yd);
            let r = rng.range(0.12, 0.22) * scale.sqrt();
            b.cone(c, r, (yard, yard + 0.12 * scale), 5, rubble, i as f32);
        }
        if site.kind == Kind::Factory {
            let brick = col(palette::BRICK);
            let c = at(0.34 * yw, -0.25 * yd);
            b.cylinder(
                c,
                0.08 * scale.sqrt(),
                (yard, yard + 0.18 * scale),
                8,
                brick,
                brick,
            );
        }
        return b.finish();
    }
    let concrete = col(palette::YARD);
    b.house((ax, az), (yw, yd), yaw, (lo, yard), 0.0, concrete, concrete);
    let hall_wall = col(if ruin {
        palette::RUIN_WALL
    } else {
        palette::HALL_WALL
    });
    let hall_roof = if ruin {
        col(palette::RUIN_ROOF)
    } else {
        accent(col(palette::HALL_ROOF))
    };
    // A hall: whole, or derelict with the middle of its roof gone (the dark inside shows).
    let hall = |b: &mut Builder, c: (f32, f32), (w, d): (f32, f32), height: f32, ridge: f32| {
        if !ruin {
            b.house(
                c,
                (w, d),
                yaw,
                (yard, yard + height),
                ridge,
                hall_wall,
                hall_roof,
            );
            return;
        }
        let inside = col(palette::RUIN_INSIDE);
        b.house(
            c,
            (w, d),
            yaw,
            (yard, yard + height),
            0.0,
            hall_wall,
            inside,
        );
        for side in [-1.0f32, 1.0] {
            // Roof plates over the outer thirds along the hall's z axis.
            let off = side * d / 3.0;
            let p = (c.0 + off * sin, c.1 + off * cos);
            b.house(
                p,
                (w * 1.02, d / 3.0),
                yaw,
                (yard + height, yard + height + 0.02 * scale),
                0.0,
                hall_roof,
                hall_roof,
            );
        }
    };
    let sector = site.sector.as_str();
    match site.kind {
        Kind::Factory => {
            let (hw, hd, hh) = (
                (0.75 + 0.22 * k) * scale.sqrt(),
                (0.5 + 0.1 * k) * scale.sqrt(),
                (0.2 + 0.04 * k) * scale,
            );
            hall(
                &mut b,
                at(-0.22 * yw, -0.12 * yd),
                (hw, hd),
                hh,
                0.07 * scale,
            );
            if size >= 2 && sector != "mine" {
                hall(
                    &mut b,
                    at(0.22 * yw, 0.28 * yd),
                    (0.6 * scale.sqrt(), 0.4 * scale.sqrt()),
                    0.13 * scale,
                    0.04 * scale,
                );
            }
            let brick = col(if ruin {
                palette::RUIN_ROOF
            } else {
                palette::BRICK
            });
            let band = col(palette::BAND);
            let cap = if ruin { brick } else { accent(brick) };
            // Chimneys with a white band and a recolourable cap (a power station has two).
            let (r, h) = ((0.07 + 0.015 * k) * scale.sqrt(), (0.85 + 0.3 * k) * scale);
            let mut stacks = vec![at(0.34 * yw, -0.25 * yd)];
            if sector == "power" {
                stacks.push(at(0.42 * yw, -0.05 * yd));
            }
            if sector == "mine" {
                stacks.clear();
            }
            for &c in &stacks {
                b.cylinder(c, r, (yard, yard + h * 0.82), 8, brick, brick);
                if !ruin {
                    b.cylinder(c, r * 0.9, (yard + h * 0.82, yard + h * 0.9), 8, band, band);
                }
                b.cylinder(
                    c,
                    r * 0.85,
                    (yard + h * if ruin { 0.82 } else { 0.9 }, yard + h),
                    8,
                    brick,
                    cap,
                );
                if state == SiteState::Active {
                    // Smoke: two puffs drifting downwind of the stack.
                    let smoke = col(palette::SMOKE);
                    for (i, &(dx, dy, rr)) in [(0.10f32, 0.10f32, 1.6f32), (0.28, 0.28, 2.1)]
                        .iter()
                        .enumerate()
                    {
                        let p = (c.0 + dx * scale.sqrt(), c.1 - 0.4 * dx * scale.sqrt());
                        let y0 = yard + h + dy * scale + 0.05 * i as f32 * scale;
                        let pr = r * rr;
                        b.frustum(p, (pr * 0.6, pr), (y0, y0 + pr * 0.8), 6, smoke, smoke);
                        b.cone(p, pr, (y0 + pr * 0.8, y0 + pr * 1.6), 6, smoke, 0.3);
                    }
                }
            }
            match sector {
                "mine" => {
                    // Headframe (two legs and the wheel housing) and a spoil heap.
                    let frame = col(if ruin {
                        palette::RUIN_ROOF
                    } else {
                        palette::HEADFRAME
                    });
                    let c = at(0.3 * yw, -0.2 * yd);
                    let fh = (0.6 + 0.15 * k) * scale;
                    for leg in [-1.0f32, 1.0] {
                        let p = (
                            c.0 + leg * 0.12 * scale.sqrt() * cos,
                            c.1 - leg * 0.12 * scale.sqrt() * sin,
                        );
                        b.house(
                            p,
                            (0.05 * scale.sqrt(), 0.05 * scale.sqrt()),
                            yaw,
                            (yard, yard + fh),
                            0.0,
                            frame,
                            frame,
                        );
                    }
                    b.house(
                        c,
                        (0.34 * scale.sqrt(), 0.14 * scale.sqrt()),
                        yaw,
                        (yard + fh, yard + fh + 0.1 * scale),
                        0.0,
                        frame,
                        accent(frame),
                    );
                    let heap = col(palette::HEAP);
                    let hc = at(0.1 * yw, 0.42 * yd);
                    b.cone(
                        hc,
                        (0.35 + 0.1 * k) * scale.sqrt(),
                        (yard, yard + (0.25 + 0.08 * k) * scale),
                        7,
                        heap,
                        0.2,
                    );
                }
                "power" if size >= 2 => {
                    // Cooling towers: wide frustums with a recolourable rim.
                    let cool = col(if ruin {
                        palette::RUIN_WALL
                    } else {
                        palette::COOLING
                    });
                    for i in 0..(size as usize - 1) {
                        let c = at(0.05 * yw + 0.32 * i as f32 * scale.sqrt(), 0.34 * yd);
                        let rr = 0.22 * scale.sqrt();
                        b.frustum(
                            c,
                            (rr, rr * 0.72),
                            (yard, yard + 0.55 * scale),
                            10,
                            cool,
                            if ruin { cool } else { accent(cool) },
                        );
                    }
                }
                _ => {
                    // Tanks.
                    let tank = col(if ruin { palette::RUST } else { palette::TANK });
                    for i in 0..(1 + size / 2) {
                        let c = at(0.1 * yw + 0.34 * i as f32 * scale.sqrt(), 0.36 * yd);
                        b.cylinder(
                            c,
                            (0.14 + 0.01 * k) * scale.sqrt(),
                            (yard, yard + 0.2 * scale),
                            8,
                            tank,
                            tank,
                        );
                    }
                }
            }
        }
        Kind::Plant => {
            hall(
                &mut b,
                at(-0.28 * yw, 0.0),
                (0.5 * scale.sqrt(), 0.4 * scale.sqrt()),
                0.14 * scale,
                0.06 * scale,
            );
            let basin = rgb(
                palette::YARD[0] * 0.92,
                palette::YARD[1] * 0.92,
                palette::YARD[2] * 0.92,
            );
            let water = if ruin {
                col(palette::RUIN_INSIDE)
            } else {
                accent(col(palette::WATER))
            };
            let r = (0.2 + 0.03 * k) * scale.sqrt();
            for i in 0..(1 + size) {
                let c = at(
                    0.12 * yw + 0.5 * i as f32 * r * 1.9 - 0.2 * r * k,
                    if i % 2 == 0 { -0.16 * yd } else { 0.2 * yd },
                );
                b.cylinder(c, r, (yard, yard + 0.07 * scale), 12, basin, water);
            }
        }
    }
    // Outflow pipe of a working site: boxes along the ground from the yard edge to the discharge
    // point.
    if let (Some((out, _)), false) = (site.outflow, ruin) {
        let (dx, dz) = (out[0] - ax, out[1] - az);
        let len = dx.hypot(dz).max(1e-3);
        let (ux, uz) = (dx / len, dz / len);
        // Leave the yard along the ray: the distance to its edge in the yard's own axes.
        let (lx, lz) = (ux * cos - uz * sin, ux * sin + uz * cos);
        let edge = (yw / 2.0 / lx.abs().max(1e-3)).min(yd / 2.0 / lz.abs().max(1e-3));
        let pipe = rgb(palette::PIPE[0], palette::PIPE[1], palette::PIPE[2]);
        let mut from = edge.min(len);
        let step = 0.4;
        while from < len - 1e-3 {
            let to = (from + step).min(len);
            let (m0, m1) = (from + 0.02, to + 0.02);
            let mid = ((m0 + m1) / 2.0, 0.0);
            let (px, pz) = (ax + ux * mid.0, az + uz * mid.0);
            let g = t.height_at(px, pz);
            let yaw_p = f32::atan2(ux, uz);
            b.house(
                (px, pz),
                (0.07 * scale.sqrt(), (m1 - m0) + 0.03),
                yaw_p,
                (g - 0.01, g + 0.07 * scale.sqrt()),
                0.0,
                pipe,
                pipe,
            );
            from = to;
        }
        // Outfall head at the river.
        let g = t.height_at(out[0], out[1]);
        b.house(
            (out[0], out[1]),
            (0.16 * scale.sqrt(), 0.16 * scale.sqrt()),
            0.0,
            (g - 0.03, g + 0.1 * scale.sqrt()),
            0.0,
            pipe,
            pipe,
        );
    }
    b.finish()
}

#[cfg(test)]
mod tests {

    #[test]
    fn wastewater_plants_read_without_register_codes() {
        assert_eq!(works_name("ARA Modling 112 MD"), "Wastewater plant Modling");
        assert_eq!(
            works_name("ARA AV Schwechat 1972 WU"),
            "Wastewater plant Schwechat"
        );
        assert_eq!(
            works_name("ARA GV Abwasserbeseitigung Raum Bad Voslau 2900 BN"),
            "Wastewater plant Abwasserbeseitigung Raum Bad Voslau"
        );
        assert_eq!(
            works_name("VOEST Linz steel works"),
            "VOEST Linz steel works"
        );
    }

    use super::*;

    fn flat_terrain() -> Terrain {
        Terrain::flat_for_tests(40, 40)
    }

    fn village(id: &str, pop: f64) -> Settlement {
        Settlement {
            id: id.into(),
            name: "Test".into(),
            unit: 0,
            x: 20.0,
            z: 20.0,
            major: 4.0,
            minor: 2.0,
            angle_deg: 20.0,
            population: vec![pop * 0.5, pop],
            demand_m3d: vec![10.0, 20.0],
            ..Settlement::default()
        }
    }

    fn factory(kind: Kind, size: u8, out: Option<([f32; 2], usize)>) -> Industry {
        Industry {
            id: "f1".into(),
            kind,
            source: "test".into(),
            name: "F".into(),
            unit: 0,
            x: 10.0,
            z: 10.0,
            size,
            area_ha: 40.0,
            load: 0.0,
            reported_kg: None,
            reported_year: 0,
            reported_estimated: false,
            year_from: 0,
            year_to: 0,
            outflow: out,
            sector: String::new(),
            sizes: Vec::new(),
            reference: String::new(),
            dates: String::new(),
        }
    }

    #[test]
    fn meshes_are_deterministic() {
        let t = flat_terrain();
        let s = village("a", 1500.0);
        let m1 = settlement_mesh(&s, 1500.0, 1.0, &t, &[]);
        let m2 = settlement_mesh(&s, 1500.0, 1.0, &t, &[]);
        assert_eq!(m1.positions, m2.positions);
        let other = settlement_mesh(&village("b", 1500.0), 1500.0, 1.0, &t, &[]);
        assert_ne!(m1.positions, other.positions);
    }

    #[test]
    fn settlements_grow_with_population() {
        let t = flat_terrain();
        let s = village("a", 3000.0);
        let small = settlement_mesh(&s, 200.0, 1.0, &t, &[]);
        let mid = settlement_mesh(&s, 1000.0, 1.0, &t, &[]);
        let big = settlement_mesh(&s, 3000.0, 1.0, &t, &[]);
        let top = |m: &MeshData| m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        // More buildings up to the blocks, then taller ones (blocks, a taller church tower).
        assert!(small.positions.len() < mid.positions.len());
        assert!(top(&big) > top(&mid), "{} {}", top(&big), top(&mid));
        assert_eq!(building_count(1e9), MAX_BUILDINGS);
    }

    #[test]
    fn faces_point_outwards() {
        let t = flat_terrain();
        let m = settlement_mesh(&village("a", 800.0), 800.0, 1.0, &t, &[]);
        for n in &m.normals {
            assert!((dot(*n, *n) - 1.0).abs() < 1e-3);
        }
        // Roofs face up, and no face points down (the ground is never drawn from below).
        assert!(m.normals.iter().any(|n| n[1] > 0.9));
        assert!(m.normals.iter().all(|n| n[1] > -0.5));
        // Every triangle's stored normal is the normal of its vertices (clockwise fronts).
        for (tri, n) in m.positions.chunks(3).zip(m.normals.chunks(3)) {
            let c = normal_of(tri[0], tri[1], tri[2]);
            assert!(dot(c, n[0]) > 0.99);
        }
    }

    #[test]
    fn factory_has_chimney_accent_and_pipe() {
        let t = flat_terrain();
        let dry = industry_mesh(&factory(Kind::Factory, 2, None), 1.0, &t);
        let wet = industry_mesh(&factory(Kind::Factory, 2, Some(([14.0, 12.0], 0))), 1.0, &t);
        assert!(wet.positions.len() > dry.positions.len());
        assert!(dry.colors.iter().any(|c| (c[3] - ACCENT).abs() < 1e-6));
        let tall = dry.positions.iter().map(|p| p[1]).fold(0.0f32, f32::max);
        let low = industry_mesh(&factory(Kind::Factory, 1, None), 1.0, &t)
            .positions
            .iter()
            .map(|p| p[1])
            .fold(0.0f32, f32::max);
        assert!(tall > low);
        let plant = industry_mesh(&factory(Kind::Plant, 2, None), 1.0, &t);
        assert!(!plant.positions.is_empty());
    }

    #[test]
    fn anchor_moves_off_the_discharge_point() {
        let f = factory(Kind::Plant, 1, Some(([10.0, 10.02], 0)));
        let (x, z) = industry_anchor(&f);
        assert!((x - 10.0).hypot(z - 10.0) > 0.5);
        let dry = factory(Kind::Plant, 1, None);
        assert_eq!(industry_anchor(&dry), (10.0, 10.0));
    }

    #[test]
    fn activity_follows_the_years() {
        let mut f = factory(Kind::Factory, 1, None);
        f.year_from = 1975;
        f.year_to = 2003;
        assert!(!f.active(1951) && f.active(1975) && f.active(2002) && !f.active(2003));
        f.year_from = 0;
        f.year_to = 0;
        assert!(f.active(1500) && f.active(2100));
    }

    #[test]
    fn numbered_names_lose_the_number() {
        assert_eq!(base_name("Lunz am See (2)"), "Lunz am See");
        assert_eq!(base_name("Lunz am See"), "Lunz am See");
        assert_eq!(base_name("Ort (Nord)"), "Ort (Nord)");
        assert_eq!(base_name("A (12)"), "A");
    }

    #[test]
    fn the_largest_settlement_of_a_municipality_is_main() {
        let mk = |m: &str, pop: f64| Settlement {
            municipality: m.into(),
            population: vec![pop],
            ..Settlement::default()
        };
        let mut s = vec![mk("1", 100.0), mk("1", 900.0), mk("2", 50.0), mk("", 10.0)];
        mark_main(&mut s);
        let main: Vec<bool> = s.iter().map(|s| s.main).collect();
        assert_eq!(main, [false, true, true, true]);
    }

    #[test]
    fn water_use_splits_public_supply_and_wells() {
        let dir = std::env::temp_dir().join(format!("upstream-sites-water-{}", std::process::id()));
        fs::create_dir_all(dir.join("landscape")).unwrap();
        fs::create_dir_all(dir.join("demand")).unwrap();
        fs::write(
            dir.join("landscape/settlements.csv"),
            "id,name,municipality,unit,x,z,major_cells,minor_cells,angle_deg,pop_1951,pop_2023,demand_1951,demand_2023\n\
             0,Ort,7,1,5,5,2,1,0,400,350,14.0,70.0\n\
             1,Ort (2),7,1,9,9,1,1,0,80,90,3.0,18.0\n",
        )
        .unwrap();
        let header =
            "unit,population,connected_population,household_public_m3d,household_self_supply_m3d\n";
        // 1951: 1000 people, 350 connected, 50 L each: 17.5 public, 32.5 from wells.
        fs::write(
            dir.join("demand/demand-1951.csv"),
            format!("{header}0,10,10,1.3,0\n1,1000,350,17.5,32.5\n"),
        )
        .unwrap();
        fs::write(
            dir.join("demand/demand-2023.csv"),
            format!("{header}0,10,10,1.3,0\n1,1000,950,123.5,6.5\n"),
        )
        .unwrap();
        let sites = Sites::load(&dir).unwrap();
        let (a, b) = (&sites.settlements[0], &sites.settlements[1]);
        assert_eq!((a.name.as_str(), b.name.as_str()), ("Ort", "Ort"));
        assert!(a.main && !b.main);
        let w = a.water_at(&sites.years, 1951);
        assert_eq!(w.population, 400.0);
        assert_eq!(w.public_m3d, 14.0);
        // 400 people times 32.5 m3/d per 1000 people.
        assert!((w.self_m3d - 13.0).abs() < 1e-9);
        assert!((w.self_sigma_m3d - SELF_SUPPLY_REL_SIGMA * 13.0).abs() < 1e-9);
        assert!((w.connected_share - 0.35).abs() < 1e-9);
        assert!((w.household_l_day - 50.0).abs() < 1e-9);
        assert!((w.total_m3d() - 27.0).abs() < 1e-9);
        // Without demand tables the wells are unknown and count as zero.
        fs::remove_dir_all(dir.join("demand")).unwrap();
        let bare = Sites::load(&dir).unwrap();
        let w = bare.settlements[0].water_at(&bare.years, 1951);
        assert_eq!((w.self_m3d, w.public_m3d), (0.0, 14.0));
        assert!(w.connected_share.is_nan());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn closed_sites_stand_derelict_then_brownfield_then_go() {
        let mut f = factory(Kind::Factory, 2, Some(([14.0, 12.0], 0)));
        f.year_from = 1960;
        f.year_to = 1980;
        assert_eq!(f.state(1955), SiteState::Planned);
        assert_eq!(f.state(1960), SiteState::Active);
        assert_eq!(f.state(1980), SiteState::Derelict);
        assert_eq!(f.state(1980 + DERELICT_YEARS), SiteState::Brownfield);
        assert_eq!(
            f.state(1980 + DERELICT_YEARS + BROWNFIELD_YEARS),
            SiteState::Gone
        );
        let t = flat_terrain();
        let active = industry_mesh_at(&f, 1970, 1.0, &t);
        let derelict = industry_mesh_at(&f, 1982, 1.0, &t);
        let brown = industry_mesh_at(&f, 1995, 1.0, &t);
        assert!(industry_mesh_at(&f, 1955, 1.0, &t).positions.is_empty());
        assert!(industry_mesh_at(&f, 2010, 1.0, &t).positions.is_empty());
        let top = |m: &MeshData| m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        // Active: smoke above the chimney; derelict: no smoke, no recolourable parts, no pipe.
        assert!(top(&active) > top(&derelict));
        assert!(active.colors.iter().any(|c| (c[3] - ACCENT).abs() < 1e-6));
        assert!(derelict.colors.iter().all(|c| c[3] == 1.0));
        assert!(!brown.positions.is_empty() && brown.positions.len() < derelict.positions.len());
        // Every vertex of a site carries the grow-in tag (index 0, the ground under the yard).
        let ground = active.uvs[0][1];
        assert!(active.uvs.iter().all(|uv| uv[0] == 0.0 && uv[1] == ground));
        assert!(active.positions.iter().all(|p| p[1] >= ground - 1e-4));
    }

    #[test]
    fn size_steps_follow_the_years() {
        let mut f = factory(Kind::Factory, 2, None);
        assert_eq!(f.size_at(1950), 2);
        f.sizes = vec![(1950, 1), (1970, 3), (1995, 2)];
        assert_eq!(f.size_at(1940), 1);
        assert_eq!(f.size_at(1969), 1);
        assert_eq!(f.size_at(1980), 3);
        assert_eq!(f.size_at(2020), 2);
    }

    #[test]
    fn sector_models_differ() {
        let t = flat_terrain();
        let mut mine = factory(Kind::Factory, 2, None);
        mine.sector = "mine".into();
        let mut power = factory(Kind::Factory, 3, None);
        power.sector = "power".into();
        let plain = industry_mesh(&factory(Kind::Factory, 2, None), 1.0, &t);
        assert_ne!(industry_mesh(&mine, 1.0, &t).positions, plain.positions);
        assert!(
            industry_mesh(&power, 1.0, &t).positions.len()
                > industry_mesh(&factory(Kind::Factory, 3, None), 1.0, &t)
                    .positions
                    .len()
        );
    }

    #[test]
    fn a_smaller_extent_draws_a_compact_town_nested_in_the_larger() {
        let t = flat_terrain();
        let s = village("a", 3000.0);
        let (full, _) = settlement_buildings(&s, 3000.0, 1.0);
        let (small, crowd) = settlement_buildings(&s, 3000.0, 0.4);
        assert!(small < full, "{small} {full}");
        assert!(crowd > 1.0, "the houses of a compact town are taller");
        let wide = settlement_mesh_at(&s, 3000.0, 1.0, 1.0, &t, &[]);
        let narrow = settlement_mesh_at(&s, 3000.0, 0.4, 1.0, &t, &[]);
        let reach = |m: &MeshData| {
            m.positions
                .iter()
                .map(|p| p[0].hypot(p[2]))
                .fold(0.0f32, f32::max)
        };
        assert!(reach(&narrow) < reach(&wide));
        // Building indices: the compact town is the first buildings of the full one.
        let max_index = |m: &MeshData| m.uvs.iter().map(|u| u[0]).fold(0.0f32, f32::max);
        assert_eq!(max_index(&narrow) as usize + 1, small);
        assert_eq!(max_index(&wide) as usize + 1, full);
        // Extent 1 is the mesh of the table population as before.
        assert_eq!(
            settlement_mesh(&s, 3000.0, 1.0, &t, &[]).positions,
            wide.positions
        );
    }

    #[test]
    fn extent_interpolates_between_table_years() {
        let mut s = village("a", 1000.0);
        assert_eq!(s.extent_at(&[1951, 2023], 1960), 1.0);
        s.extent = vec![0.5, 1.0];
        assert_eq!(s.extent_at(&[1951, 2023], 1940), 0.5);
        assert!((s.extent_at(&[1951, 2023], 1987) - 0.75).abs() < 1e-9);
    }

    #[test]
    fn year_interpolation() {
        let s = village("a", 1000.0);
        let (p, d) = s.at_year(&[1951, 2023], 1951);
        assert_eq!((p, d), (500.0, 10.0));
        let (p, _) = s.at_year(&[1951, 2023], 2100);
        assert_eq!(p, 1000.0);
        let (p, _) = s.at_year(&[1951, 2023], 1987);
        assert!((p - 750.0).abs() < 1e-6);
    }
}

#[cfg(test)]
mod avoid_tests {
    use super::*;

    #[test]
    fn buildings_keep_clear_of_industrial_yards() {
        let t = Terrain::flat_for_tests(40, 40);
        let s = Settlement {
            id: "a".into(),
            name: "Test".into(),
            unit: 0,
            x: 20.0,
            z: 20.0,
            major: 4.0,
            minor: 3.0,
            angle_deg: 0.0,
            population: vec![1000.0],
            demand_m3d: vec![10.0],
            ..Settlement::default()
        };
        let free = settlement_mesh(&s, 1000.0, 1.0, &t, &[]);
        let disk = [(20.0, 20.0, 2.4)];
        let kept = settlement_mesh(&s, 1000.0, 1.0, &t, &disk);
        let inside = |m: &MeshData| {
            m.positions
                .iter()
                .filter(|p| p[0].hypot(p[2]) < 0.9)
                .count()
        };
        assert!(inside(&free) > 0);
        assert_eq!(inside(&kept), 0);
    }
}
