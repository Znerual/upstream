//! Own water of industry and power stations by unit and year: the table `demand/works.csv` of a package
//! (`pipeline/works_water.py`, from the national record and the works of the map), the demands of a season for
//! [`upstream_sim::water_use::works`], and what the works got. `docs/modules/water-use.md`, "Works".

use std::path::Path;

use upstream_game::summary::WorksWater;
use upstream_sim::water_use::{
    allocate::Sector,
    works::{WorksDemand, WorksSystem, WorksUse},
};

use crate::game::Game;
use crate::landscape_views::grouped;
use crate::package::Table;
use crate::water::ActionParams;

/// The table's name in the folder `demand/` of a package.
pub const FILE: &str = "works.csv";

/// Largest share of the outflow of a reach that its works take in a day (`[works] max_river_share`).
const MAX_RIVER_SHARE: f64 = 0.5;

/// Works of one row: a named plant, or the small users of a unit (empty name).
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub unit: usize,
    pub sector: Sector,
    pub name: String,
    pub river_share: f64,
    pub consumptive: f64,
    /// m3/day in every year of [`WorksTable::years`].
    m3d: Vec<f64>,
}

/// `demand/works.csv`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorksTable {
    years: Vec<f64>,
    pub places: Vec<Place>,
    pub max_river_share: f64,
}

/// Index of the sector in the pairs industry, power stations.
pub fn index(sector: Sector) -> usize {
    usize::from(sector == Sector::Energy)
}

impl WorksTable {
    pub fn parse(text: &str, units: usize) -> Result<Self, String> {
        let t = Table::parse(text, FILE)?;
        let number = |r: usize, c: usize| -> Result<f64, String> {
            let v: f64 = (t.cell(r, c).trim().parse())
                .map_err(|_| format!("{FILE}: bad number {:?}", t.cell(r, c)))?;
            if v.is_finite() && v >= 0.0 {
                Ok(v)
            } else {
                Err(format!("{FILE}: bad number {v}"))
            }
        };
        let header: Vec<&str> = text
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .split(',')
            .collect();
        let years: Vec<(usize, f64)> = header
            .iter()
            .enumerate()
            .filter_map(|(k, h)| Some((k, h.strip_prefix('y')?.parse().ok()?)))
            .collect();
        if years.is_empty() || !years.is_sorted_by(|a, b| a.1 < b.1) {
            return Err(format!("{FILE}: no rising years"));
        }
        let (u, s, n, r, c) = (
            t.column("unit")?,
            t.column("sector")?,
            t.column("name")?,
            t.column("river_share")?,
            t.column("consumptive")?,
        );
        let places = (0..t.len())
            .map(|k| {
                let unit: usize =
                    (t.cell(k, u).parse()).map_err(|_| format!("{FILE}: bad unit"))?;
                if unit >= units {
                    return Err(format!("{FILE}: unit {unit} does not exist"));
                }
                Ok(Place {
                    unit,
                    sector: match t.cell(k, s) {
                        "industry" => Sector::Industry,
                        "energy" => Sector::Energy,
                        other => return Err(format!("{FILE}: unknown sector {other:?}")),
                    },
                    name: t.cell(k, n).to_string(),
                    river_share: number(k, r)?.min(1.0),
                    consumptive: number(k, c)?.min(1.0),
                    m3d: (years.iter())
                        .map(|(y, _)| number(k, *y))
                        .collect::<Result<_, _>>()?,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            years: years.into_iter().map(|y| y.1).collect(),
            places,
            max_river_share: MAX_RIVER_SHARE,
        })
    }

    /// The table of a package, `None` without the file or where the water-use table switches the works off
    /// (`[works] enabled = false`).
    pub fn load(package_dir: &Path, water_use_toml: &str) -> Result<Option<Self>, String> {
        let table: toml::Value =
            toml::from_str(water_use_toml).map_err(|e| format!("water_use.toml: {e}"))?;
        let rule = |k: &str| table.get("works").and_then(|w| w.get(k));
        let path = package_dir.join("demand").join(FILE);
        if rule("enabled").and_then(toml::Value::as_bool) == Some(false) || !path.exists() {
            return Ok(None);
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut t = Self::parse(&text, usize::MAX)?;
        if let Some(v) = rule("max_river_share").and_then(toml::Value::as_float) {
            t.max_river_share = v.clamp(0.0, 1.0);
        }
        Ok(Some(t))
    }

    /// Water of a place in a year, m3/day: linear between the years of the table, the first and the last value hold outside.
    pub fn m3d(&self, place: &Place, year: f64) -> f64 {
        let k = self.years.partition_point(|y| *y <= year);
        if k == 0 {
            return place.m3d[0];
        }
        let Some(next) = self.years.get(k) else {
            return place.m3d[k - 1];
        };
        let (a, b) = (self.years[k - 1], place.m3d[k - 1]);
        b + (year - a) / (next - a) * (place.m3d[k] - b)
    }

    /// Sets the demands of a season. `factors` act on the units `own` says the player governs: the link to output
    /// (industry, power stations) and the permit scale of the pumping quota.
    pub fn open_season(
        &self,
        works: &mut WorksSystem,
        year: f64,
        (factors, permit_scale): ([f64; 2], f64),
        params: &ActionParams,
        mean_outflow_m3s: &[f64],
        own: impl Fn(usize) -> bool,
    ) {
        let mut demands: Vec<WorksDemand> = Vec::new();
        for p in &self.places {
            let governed = own(p.unit);
            let recorded = self.m3d(p, year);
            let m3d = recorded
                * if governed {
                    factors[index(p.sector)]
                } else {
                    1.0
                };
            // The quota is one for groundwater: it cuts the part of the permit that the wells give.
            let quota = if governed { permit_scale } else { 1.0 };
            let licensed = m3d.max(recorded) * params.water.permit_headroom;
            let from_wells = 1.0 - p.river_share;
            let permit = licensed * (p.river_share + from_wells * quota);
            let wells = from_wells * m3d.min(licensed * quota);
            match demands
                .iter_mut()
                .find(|d| d.unit == p.unit && d.sector == p.sector)
            {
                Some(d) => {
                    let sum = d.m3d + m3d;
                    if sum > 0.0 {
                        d.consumptive = (d.consumptive * d.m3d + p.consumptive * m3d) / sum;
                    }
                    d.m3d = sum;
                    d.wells_m3d += wells;
                    d.permit_m3d = d.permit_m3d.map(|x| x + permit);
                }
                None => demands.push(WorksDemand {
                    unit: p.unit,
                    sector: p.sector,
                    m3d,
                    wells_m3d: wells,
                    consumptive: p.consumptive,
                    permit_m3d: Some(permit),
                    seniority: params.seniority_of(p.sector),
                    governed,
                    mean_flow_m3d: mean_outflow_m3s.get(p.unit).copied().unwrap_or(0.0) * 86_400.0,
                }),
            }
        }
        works.max_river_share = self.max_river_share;
        works.open_season(&demands);
    }
}

/// The season's account by unit for the society crate, the units `own` only.
pub fn by_unit(season: &[WorksUse], own: impl Fn(usize) -> bool) -> Vec<WorksWater> {
    let mut out: Vec<WorksWater> = Vec::new();
    for u in season.iter().filter(|u| own(u.unit)) {
        let k = index(u.sector);
        let at = out
            .iter()
            .position(|w| w.unit == u.unit)
            .unwrap_or_else(|| {
                out.push(WorksWater {
                    unit: u.unit,
                    requested_m3: [0.0; 2],
                    delivered_m3: [0.0; 2],
                });
                out.len() - 1
            });
        out[at].requested_m3[k] += u.requested_m3;
        out[at].delivered_m3[k] += u.delivered_m3;
    }
    out
}

/// Rows of the inspector of the view Water use: what the works of a unit take themselves and from where.
pub fn view_rows(game: &Game, unit: usize) -> Vec<(String, String)> {
    let Some(works) = game.basin().water.as_ref().and_then(|w| w.works.as_ref()) else {
        return Vec::new();
    };
    (works.demands())
        .filter(|(u, _, m3d)| *u == unit && *m3d >= 1.0)
        .flat_map(|(u, sector, m3d)| {
            let label = if sector == Sector::Energy {
                "Power stations, own water"
            } else {
                "Industry, own water"
            };
            let mut rows = vec![(label.to_string(), format!("{} m3/day", grouped(m3d)))];
            let used = (works.latest().iter()).find(|w| w.unit == u && w.sector == sector);
            if let Some(w) = used.filter(|w| w.requested_m3 > 0.0) {
                let taken = (w.river_m3 + w.wells_m3).max(1e-9);
                rows.push((
                    "Taken from (last season)".to_string(),
                    format!(
                        "river {:.0} %, own wells {:.0} %; {:.0} % of the demand delivered",
                        100.0 * w.river_m3 / taken,
                        100.0 * w.wells_m3 / taken,
                        100.0 * w.delivered_m3 / w.requested_m3
                    ),
                ));
            }
            rows
        })
        .collect()
}

/// Sentence of the legend of the view Water use on the works of the units `own`.
pub fn view_statement(game: &Game, own: impl Fn(usize) -> bool) -> Option<String> {
    let works = game.basin().water.as_ref()?.works.as_ref()?;
    let mut m3d = [0.0; 2];
    for (_, sector, q) in works.demands().filter(|d| own(d.0)) {
        m3d[index(sector)] += q;
    }
    (m3d[0] + m3d[1] >= 1.0).then(|| {
        format!(
            " Not in the colours: industry takes {} m3/day from rivers and its own wells, power stations {} m3/day; nearly all of it returns to the rivers.",
            grouped(m3d[0]),
            grouped(m3d[1])
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "unit,sector,name,river_share,consumptive,y1980,y2000,y2020\n\
        0,industry,Steel works,0.9,0.03,1000,2000,2000\n\
        0,industry,,0.0,0.03,100,100,100\n\
        1,energy,Power station,1.0,0.015,0,500,0\n";

    #[test]
    fn the_table_gives_the_water_of_a_year() {
        let t = WorksTable::parse(TABLE, 2).unwrap();
        let at = |k: usize, y: f64| t.m3d(&t.places[k], y);
        assert_eq!(
            (at(0, 1950.0), at(0, 1990.0), at(0, 2050.0)),
            (1000.0, 1500.0, 2000.0)
        );
        assert_eq!((at(2, 2000.0), at(2, 2010.0)), (500.0, 250.0));
        assert!(WorksTable::parse(TABLE, 1).is_err());
        assert!(WorksTable::parse(&TABLE.replace("energy", "tourism"), 2).is_err());
        assert!(WorksTable::parse(&TABLE.replace("1000", "-1"), 2).is_err());
    }

    #[test]
    fn a_season_adds_the_places_of_a_unit_and_keeps_foreign_units_free_of_the_law() {
        let t = WorksTable::parse(TABLE, 2).unwrap();
        let actions = include_str!("../../../regions/common/actions.toml");
        let p = ActionParams::from_toml(actions).unwrap();
        let mut w = WorksSystem::new(0.5);
        t.open_season(&mut w, 2000.0, ([0.5, 0.1], 0.5), &p, &[10.0, 10.0], |u| {
            u == 0
        });
        let law = upstream_sim::water_use::allocate::Law {
            model: upstream_sim::water_use::allocate::Model::Proportional,
            enforce_permits: false,
            env_flow: upstream_sim::water_use::allocate::EnvFlow::Off,
        };
        w.day(&[1e6, 1e6], &[1e6, 1e6], &law);
        let season = w.season();
        assert_eq!(season.len(), 2);
        assert!((season[0].requested_m3 - 1050.0).abs() < 1e-9);
        assert!((season[0].wells_m3 - 150.0).abs() < 1e-9);
        assert_eq!(season[1].requested_m3, 500.0);
        let own = by_unit(season, |u| u == 0);
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].requested_m3[1], 0.0);
    }

    /// The groundwater quota cuts what wells give and leaves the water from the river.
    #[test]
    fn the_quota_of_groundwater_spares_the_river() {
        let head = "unit,sector,name,river_share,consumptive,y2000\n";
        let table =
            format!("{head}0,industry,Cooling,1.0,0.0,1000\n1,industry,Wells,0.0,0.0,1000\n");
        let t = WorksTable::parse(&table, 2).unwrap();
        let p =
            ActionParams::from_toml(include_str!("../../../regions/common/actions.toml")).unwrap();
        let mut w = WorksSystem::new(0.5);
        t.open_season(&mut w, 2000.0, ([1.0, 1.0], 0.5), &p, &[10.0, 10.0], |_| {
            true
        });
        let law = upstream_sim::water_use::allocate::Law {
            model: upstream_sim::water_use::allocate::Model::Proportional,
            enforce_permits: true,
            env_flow: upstream_sim::water_use::allocate::EnvFlow::Off,
        };
        w.day(&[1e6, 1e6], &[1e6, 1e6], &law);
        assert!((w.season()[0].delivered_m3 - 1000.0).abs() < 1e-9);
        let wells = 1000.0 * p.water.permit_headroom * 0.5;
        assert!((w.season()[1].delivered_m3 - wells).abs() < 1e-9);
    }

    #[test]
    fn the_switch_takes_the_works_out() {
        let dir = std::env::temp_dir().join(format!("upstream-works-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("demand")).unwrap();
        std::fs::write(dir.join("demand").join(FILE), TABLE).unwrap();
        let load = |t: &str| WorksTable::load(&dir, t).unwrap();
        assert_eq!(load("").unwrap().places.len(), 3);
        assert_eq!(
            load("[works]\nmax_river_share = 0.3\n")
                .unwrap()
                .max_river_share,
            0.3
        );
        assert!(load("[works]\nenabled = false\n").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(load("").is_none());
    }
}
