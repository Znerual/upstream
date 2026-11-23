//! Command-line support for wetlands.
//!
//! - `upstream-cli wetlands extent <units_dir> --code RASTER:CODE,CODE --out CSV` counts the
//!   cells of a raster of dataset codes (`pipeline/landcover_rasters.py`) that carry one of the
//!   listed codes; `--pct RASTER[,RASTER]` instead sums rasters of area percent per cell (GLWD
//!   class layers from `pipeline/wetland_rasters.py`, clamped to 100). Both write the table
//!   `unit,share,source` of wetland shares of the unit area that `basin --wetlands` reads.
//!   `--exclude MASK[,MASK]` drops every cell where a mask raster is 1 (the GLWD cells that
//!   overlap a modelled lake or reservoir, `wetland_rasters.py lakes`): that water is a lake
//!   in the model, so it is no wetland and no restoration potential.
//! - `upstream-cli basin ... --wetlands CSV [--wetland-params TOML] [--wetland-scale F]`:
//!   attaches the wetland layer (see [`upstream_sim::wetland`]); `--wetland-scale` multiplies
//!   every share (for example 0.5 for a drained state).

use std::fs;

use upstream_sim::basin::Basin;
use upstream_sim::wetland::{WetlandLayer, WetlandParams, parse_shares};

use crate::landcover_cmd::{read_codes, read_labels};
use crate::{Options, field, read_csv};

const DEFAULT_PARAMS: &str = "regions/common/wetlands.toml";

/// Wetland layer settings of a basin run.
#[derive(Clone)]
pub struct Settings {
    shares_text: String,
    params: WetlandParams,
    scale: f64,
}

impl Settings {
    /// Reads `--wetlands`, `--wetland-params` and `--wetland-scale`; `None` without
    /// `--wetlands`.
    pub fn load(options: &Options) -> Result<Option<Self>, String> {
        let Some(path) = options.0.get("wetlands") else {
            return Ok(None);
        };
        let shares_text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        parse_shares(&shares_text, 1 << 24)?;
        let params_path = options
            .0
            .get("wetland-params")
            .map_or(DEFAULT_PARAMS, String::as_str);
        let params = WetlandParams::from_toml(
            &fs::read_to_string(params_path).map_err(|e| format!("{params_path}: {e}"))?,
        )
        .map_err(|e| format!("{params_path}: {e}"))?;
        let scale: f64 = options.get("wetland-scale", 1.0)?;
        println!("wetlands: shares from {path}, parameters from {params_path}, scale {scale}");
        Ok(Some(Self {
            shares_text,
            params,
            scale,
        }))
    }

    /// Attaches the layer to a basin built with the land-cover layer (if any).
    pub fn attach(&self, basin: Basin) -> Basin {
        let n = basin.columns.len();
        let shares = parse_shares(&self.shares_text, n)
            .expect("wetland table does not fit the basin")
            .into_iter()
            .map(|s| s * self.scale)
            .collect();
        basin.with_wetlands(WetlandLayer::new(self.params.clone(), shares))
    }
}

/// Cells to leave out: 1 in any of the comma-separated mask rasters (uint16, 65535 no data).
fn excluded_cells(list: Option<&String>, cells: usize) -> Result<Vec<bool>, String> {
    let mut out = vec![false; cells];
    let Some(list) = list else {
        return Ok(out);
    };
    for path in list.split(',') {
        let mask = read_codes(&format!("{path}.bin"))?;
        if mask.len() != cells {
            return Err(format!("{path}: does not match the unit label grid"));
        }
        exclude_where_set(&mut out, &mask);
    }
    Ok(out)
}

/// Marks the cells whose mask value is 1 (0 keeps a cell, 65535 is no data).
fn exclude_where_set(out: &mut [bool], mask: &[u16]) {
    for (o, &m) in out.iter_mut().zip(mask) {
        if m == 1 {
            *o = true;
        }
    }
}

/// `upstream-cli wetlands extent ...`.
pub fn run(args: &[String]) -> Result<(), String> {
    let [verb, units_dir, rest @ ..] = args else {
        return Err("usage: wetlands extent <units_dir> (--code RASTER:CODE,.. | --pct RASTER,..) [--exclude MASK,..] --out CSV".into());
    };
    if verb != "extent" {
        return Err(format!("unknown wetlands command {verb:?}"));
    }
    let options = Options::parse(rest)?;
    let out = options.0.get("out").ok_or("--out CSV is required")?;
    let labels = read_labels(units_dir)?;
    let units = labels
        .iter()
        .filter(|&&l| l != usize::MAX)
        .max()
        .map_or(0, |m| m + 1);
    let mut cells = vec![0usize; units];
    for &l in labels.iter().filter(|&&l| l != usize::MAX) {
        cells[l] += 1;
    }
    let excluded = excluded_cells(options.0.get("exclude"), labels.len())?;
    let mut wet = vec![0.0f64; units];
    let mut source;
    if let Some(spec) = options.0.get("code") {
        let (path, codes) = spec
            .split_once(':')
            .ok_or("--code expects RASTER:CODE,CODE")?;
        let codes: Vec<u16> = codes
            .split(',')
            .map(|c| c.trim().parse().map_err(|_| format!("bad code {c:?}")))
            .collect::<Result<_, _>>()?;
        let raster = read_codes(&format!("{path}.bin"))?;
        if raster.len() != labels.len() {
            return Err(format!("{path}: does not match the unit label grid"));
        }
        for (k, (&l, &c)) in labels.iter().zip(&raster).enumerate() {
            if l != usize::MAX && !excluded[k] && codes.contains(&c) {
                wet[l] += 1.0;
            }
        }
        source = format!("codes {codes:?} of {path}");
    } else if let Some(list) = options.0.get("pct") {
        let rasters = list
            .split(',')
            .map(|p| read_codes(&format!("{p}.bin")))
            .collect::<Result<Vec<_>, _>>()?;
        if rasters.iter().any(|r| r.len() != labels.len()) {
            return Err("a percent raster does not match the unit label grid".into());
        }
        for (k, &l) in labels.iter().enumerate() {
            if l == usize::MAX || excluded[k] {
                continue;
            }
            let pct: f64 = rasters
                .iter()
                .map(|r| if r[k] <= 100 { f64::from(r[k]) } else { 0.0 })
                .sum();
            wet[l] += pct.min(100.0) / 100.0;
        }
        source = format!("percent rasters {list}");
    } else {
        return Err("give --code or --pct".into());
    }
    if let Some(list) = options.0.get("exclude") {
        let n = labels
            .iter()
            .zip(&excluded)
            .filter(|(l, e)| **l != usize::MAX && **e)
            .count();
        println!("excluded {n} cells of the masks {list}");
        source = format!("{source} without the cells of {list}");
    }
    let area = {
        let rows = read_csv(&format!("{units_dir}/units.csv"))?;
        rows.iter()
            .map(|r| field(r, "area_km2"))
            .collect::<Result<Vec<f64>, _>>()?
    };
    let mut text = String::from("unit,share,wetland_km2,source\n");
    let (mut total_wet, mut total_area) = (0.0, 0.0);
    for u in 0..units {
        let share = if cells[u] > 0 {
            wet[u] / cells[u] as f64
        } else {
            0.0
        };
        total_wet += share * area[u];
        total_area += area[u];
        if share > 0.0 {
            text.push_str(&format!(
                "{u},{share:.6},{:.4},\"{source}\"\n",
                share * area[u]
            ));
        }
    }
    if let Some(dir) = std::path::Path::new(out).parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if std::path::Path::new(out).exists() {
        return Err(format!("{out} exists; not overwriting"));
    }
    fs::write(out, text).map_err(|e| e.to_string())?;
    println!(
        "{units} units, wetland {total_wet:.2} km2 of {total_area:.1} km2 ({:.2} %) from {source}; table in {out}",
        100.0 * total_wet / total_area
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::exclude_where_set;

    #[test]
    fn only_cells_set_to_one_are_excluded() {
        let mut out = vec![false; 4];
        exclude_where_set(&mut out, &[0, 1, 65535, 1]);
        assert_eq!(out, vec![false, true, false, true]);
        // A second mask adds to the first.
        exclude_where_set(&mut out, &[1, 0, 0, 0]);
        assert_eq!(out, vec![true, true, false, true]);
    }
}
