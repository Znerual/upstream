//! `upstream-cli avalanche build <inputs> <out> --region <regions/x> --common <regions/common> --wind <era5land-raw>`: the tables of the
//! avalanche model for the folder `avalanche/` of a package (`docs/modules/avalanche.md`). `inputs` is written by
//! `pipeline/avalanche_tables.py`; `--wind` is the folder of the hourly reanalysis of the region (`pipeline/export_era5land.py`).

use std::io::Read;
use std::path::Path;

use upstream_sim::avalanche::terrain::{self, CrestWind, Rasters, Rules};
use upstream_sim::avalanche::{Params, SECTORS, Tables};

use crate::Options;

const USAGE: &str = "avalanche build <inputs> <out> --region DIR --common DIR --wind DIR";
/// Variables per hour in the node files, and the place of the eastward and northward wind.
const NODE: usize = 7;
const WIND: [usize; 2] = [4, 5];

fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn table(file: &Path, key: &str) -> Result<toml::Value, String> {
    let doc: toml::Table = text(file)?
        .parse()
        .map_err(|e| format!("{}: {e}", file.display()))?;
    doc.get(key)
        .cloned()
        .ok_or(format!("{}: no [{key}]", file.display()))
}

fn json(path: &Path) -> Result<serde_json::Value, String> {
    serde_json::from_str(&text(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Month of every day from the first of January of `year`, `day` days later on.
fn months(year: i32, day: usize) -> impl Iterator<Item = u32> {
    let leap = |y: i32| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    (year..)
        .flat_map(move |y| {
            let february = 28 + usize::from(leap(y));
            [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
                .into_iter()
                .zip(1..)
                .flat_map(|(n, m)| std::iter::repeat_n(m, n))
        })
        .skip(day)
}

/// Winter wind components of a node, hour by hour.
fn node_wind(path: &Path, winter: &[bool]) -> Result<Vec<(f64, f64)>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|mut f| f.read_to_end(&mut bytes))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() != winter.len() * 24 * NODE * 4 {
        return Err(format!("{}: {} bytes", path.display(), bytes.len()));
    }
    let at = |hour: usize, k: usize| {
        let b = 4 * (hour * NODE + k);
        f64::from(f32::from_le_bytes([
            bytes[b],
            bytes[b + 1],
            bytes[b + 2],
            bytes[b + 3],
        ]))
    };
    Ok((0..winter.len() * 24)
        .filter(|h| winter[h / 24])
        .map(|h| (at(h, WIND[0]), at(h, WIND[1])))
        .collect())
}

/// Wind rose of every unit from the nearest node of the reanalysis.
fn roses(
    folder: &Path,
    points: &str,
    months_of_winter: &[u32],
    factor: f64,
) -> Result<String, String> {
    let header = json(&folder.join("era5land.json"))?;
    let bad = || {
        format!(
            "{}/era5land.json: nodes, hours or first_hour_utc",
            folder.display()
        )
    };
    let nodes: Vec<(f64, f64)> = header["nodes"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|n| Some((n["latitude"].as_f64()?, n["longitude"].as_f64()?)))
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    let hours = header["hours"].as_u64().ok_or_else(bad)? as usize;
    let first = header["first_hour_utc"].as_str().ok_or_else(bad)?;
    let date: Vec<usize> = first
        .get(..10)
        .ok_or_else(bad)?
        .split('-')
        .map(|p| p.parse().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    if date.len() != 3 || date[1] != 1 || !first.ends_with("T00") || date[2] == 0 {
        return Err(format!(
            "{}: the hours must start in January at 00 UTC",
            bad()
        ));
    }
    let winter: Vec<bool> = months(date[0] as i32, date[2] - 1)
        .take(hours / 24)
        .map(|m| months_of_winter.contains(&m))
        .collect();
    let mut known: Vec<Option<[f64; SECTORS]>> = vec![None; nodes.len()];
    let mut out = format!("{}\n", Tables::ROSE);
    for line in points.lines().skip(1) {
        let v: Vec<f64> = line
            .split(',')
            .map(|x| x.parse().map_err(|_| format!("unit_points.csv: {line}")))
            .collect::<Result<_, _>>()?;
        let [unit, lat, lon] = v[..] else {
            return Err(format!("unit_points.csv: {line}"));
        };
        let distance =
            |n: &(f64, f64)| (n.0 - lat).powi(2) + ((n.1 - lon) * lat.to_radians().cos()).powi(2);
        let near = (0..nodes.len())
            .min_by(|a, b| distance(&nodes[*a]).total_cmp(&distance(&nodes[*b])))
            .ok_or_else(bad)?;
        let rose = match known[near] {
            Some(r) => r,
            None => {
                let wind = node_wind(&folder.join(format!("node_{near}.bin")), &winter)?;
                *known[near].insert(terrain::rose(wind.into_iter(), factor))
            }
        };
        out.push_str(&format!("{unit}"));
        rose.iter().for_each(|s| out.push_str(&format!(",{s:.4}")));
        out.push('\n');
    }
    Ok(out)
}

pub fn run(step: &str, rest: &[String]) -> Result<(), String> {
    let ("build", [inputs, out, options @ ..]) = (step, rest) else {
        return Err(USAGE.into());
    };
    let o = Options::parse(options)?;
    let option = |name: &str| o.0.get(name).ok_or(format!("{USAGE}: --{name} is missing"));
    let common = Path::new(option("common")?).join("avalanche.toml");
    let region = Path::new(option("region")?).join("avalanche.toml");
    let fail = |e: toml::de::Error| format!("avalanche.toml: {e}");
    let rules: Rules = table(&common, "terrain")?.try_into().map_err(fail)?;
    let params: Params = table(&common, "snow")?.try_into().map_err(fail)?;
    let crest: CrestWind = table(&region, "crest_wind")?.try_into().map_err(fail)?;
    let inputs = Path::new(inputs);
    let grid = json(&inputs.join("grid.json"))?;
    let size = |k: &str| grid[k].as_f64().ok_or(format!("grid.json: {k}"));
    let raw = |name: &str| std::fs::read(inputs.join(name)).map_err(|e| format!("{name}: {e}"));
    let u16s = |name: &str| -> Result<Vec<u16>, String> {
        Ok(raw(name)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect())
    };
    let height: Vec<f32> = raw("dem.f32")?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let (units, regions, paths) = (u16s("units.u16")?, u16s("regions.u16")?, u16s("paths.u16")?);
    let rasters = Rasters {
        rows: size("rows")? as usize,
        cols: size("cols")? as usize,
        cell_m: size("cell_m")?,
        height_m: &height,
        units: &units,
        regions: &regions,
        paths: &paths,
    };
    let [cells, region_cells, path_cells] = terrain::tables(&rasters, &rules, &crest)?;
    let points = text(&inputs.join("unit_points.csv"))?;
    // The threshold is not applied to the rose: the factor only scales all shares alike.
    let rose = roses(
        Path::new(option("wind")?),
        &points,
        &params.months,
        crest.a.exp(),
    )?;
    // Regions without release terrain have no danger level: they are left out and the others numbered again.
    let (region_names, region_cells) = compact(&text(&inputs.join("regions.csv"))?, &region_cells)?;
    let tables = Tables::parse(
        [&cells, &region_names, &region_cells, &rose],
        points.lines().count() - 1,
    )?;
    let out = Path::new(out);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let files = Tables::FILES
        .into_iter()
        .zip([cells, region_names, region_cells, rose]);
    for (name, content) in files.chain([
        ("paths.csv", text(&inputs.join("paths.csv"))?),
        ("path_cells.csv", path_cells),
    ]) {
        let p = out.join(name);
        std::fs::write(&p, content).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    let area: f64 = tables.cells.iter().flat_map(|c| c.release_km2).sum();
    println!(
        "avalanche: {} cells with {area:.0} km2 of release terrain, {} regions",
        tables.cells.len(),
        tables.regions.len()
    );
    Ok(())
}

/// Drops the regions that no row of `cells` names.
fn compact(names: &str, cells: &str) -> Result<(String, String), String> {
    let of = |line: &str| {
        line.split_once(',')
            .map(|(k, rest)| (k.to_string(), rest.to_string()))
    };
    let rows: Vec<(String, String)> = cells.lines().skip(1).filter_map(of).collect();
    let (mut out, mut links) = (
        format!("{}\n", Tables::REGIONS),
        format!("{}\n", Tables::REGION_CELLS),
    );
    let mut next = 0;
    for (old, id) in names.lines().skip(1).filter_map(of) {
        let mut own = rows.iter().filter(|r| r.0 == old).peekable();
        if own.peek().is_none() {
            continue;
        }
        out.push_str(&format!("{next},{id}\n"));
        own.for_each(|r| links.push_str(&format!("{next},{}\n", r.1)));
        next += 1;
    }
    Ok((out, links))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_follow_the_calendar() {
        let m: Vec<u32> = months(1951, 1).take(364 + 366).collect();
        assert_eq!((m[29], m[30], m[363], m[364]), (1, 2, 12, 1));
        // 29 February 1952.
        assert_eq!((m[364 + 59], m[364 + 60]), (2, 3));
    }

    #[test]
    fn regions_without_terrain_are_left_out() {
        let (names, cells) =
            compact("region,id\n0,A\n1,B\n", "region,unit,band,km2\n1,5,2,3.0\n").unwrap();
        assert_eq!(
            (names.as_str(), cells.as_str()),
            ("region,id\n0,B\n", "region,unit,band,km2\n0,5,2,3.0\n")
        );
    }
}
