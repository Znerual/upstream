//! Per-class land-cover parameters, read from a region or common TOML table
//! (`regions/common/landcover.toml`, which cites the source of every column).

use std::collections::BTreeMap;

/// Parameters of one land-cover class.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ClassParams {
    pub name: String,
    /// Group the class belongs to; datasets that resolve only the group (for example tree
    /// cover) fill the group, and a finer layer splits it into its classes.
    pub group: String,
    /// True for classes that run a land column; false for open water and ice, which other
    /// modules handle.
    pub land: bool,
    /// Crop coefficient on reference evapotranspiration at the dormant and the peak season.
    pub kc_min: f64,
    pub kc_max: f64,
    /// Leaf area index range, m2 m-2.
    pub lai_min: f64,
    pub lai_max: f64,
    /// Canopy water storage per unit leaf area index, mm.
    pub lai_storage_mm: f64,
    /// Evaporation during rain relative to rain (Gash), dimensionless.
    pub wet_evap_ratio: f64,
    /// Effective rooting depth, m (relative scaling of the soil store).
    pub root_depth_m: f64,
    /// Albedo without and with snow cover.
    pub albedo_free: f64,
    pub albedo_snow: f64,
    /// Degree-day melt factor relative to open land.
    pub melt_scale: f64,
    /// Share of the class that sheds rain and melt directly to the river, 0 to 1.
    pub impervious: f64,
    /// Share of the stomatal CO2 response that applies, 0 to 1.
    pub co2_sensitivity: f64,
    /// Infiltration capacity of the class's surface relative to the reference surface of the
    /// layered soil ([`crate::soil`]); optional in the table, default 1.
    pub infiltration_factor: f64,
    /// Root distribution coefficient `b` of `1 - b^d` (Jackson et al. 1996) for the layered
    /// soil; optional in the table, default 0.966 (all biomes).
    pub root_beta: f64,
    /// Exposure of the class to the unit's compaction, 0 to 1: the class's compacted share is
    /// the unit's compaction (the compacted share of the fields) times this factor. Optional in
    /// the table, default 1 (every class takes the unit's compaction, as before the column).
    pub compaction_exposure: f64,
}

/// All classes plus the global phenology and CO2 constants.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassTable {
    /// Every class of the table in file order, land and other.
    pub classes: Vec<ClassParams>,
    /// Day of year of the canopy peak.
    pub peak_doy: f64,
    /// CO2 concentration at which the reference-crop resistance applies, ppm.
    pub co2_reference_ppm: f64,
    /// Rise of the dimensionless surface-to-aerodynamic resistance term per ppm and per
    /// m s-1 of wind (Yang et al. 2019).
    pub co2_slope_per_ppm: f64,
}

impl ClassTable {
    /// Parses the TOML text of a class table.
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: toml::Table =
            toml::from_str(text).map_err(|e| format!("landcover table: {e}"))?;
        let number = |t: &toml::Table, key: &str, what: &str| -> Result<f64, String> {
            t.get(key)
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .ok_or(format!("landcover table: {what} needs {key}"))
        };
        let section = |name: &str| -> Result<&toml::Table, String> {
            root.get(name)
                .and_then(toml::Value::as_table)
                .ok_or(format!("landcover table: missing [{name}]"))
        };
        let phenology = section("phenology")?;
        let co2 = section("co2")?;
        let rows = root
            .get("class")
            .and_then(toml::Value::as_array)
            .ok_or("landcover table: no [[class]] entries")?;
        let mut classes = Vec::new();
        for row in rows {
            let t = row.as_table().ok_or("landcover table: bad [[class]]")?;
            let text = |key: &str| -> Result<String, String> {
                t.get(key)
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
                    .ok_or(format!("landcover table: class needs {key}"))
            };
            let name = text("name")?;
            let land = match text("kind")?.as_str() {
                "land" => true,
                "other" => false,
                k => return Err(format!("landcover table: class {name}: unknown kind {k:?}")),
            };
            let group = text("group")?;
            let mut p = ClassParams {
                name: name.clone(),
                group,
                land,
                kc_min: 1.0,
                kc_max: 1.0,
                lai_min: 0.0,
                lai_max: 0.0,
                lai_storage_mm: 0.2,
                wet_evap_ratio: 0.0,
                root_depth_m: 1.0,
                albedo_free: 0.2,
                albedo_snow: 0.7,
                melt_scale: 1.0,
                impervious: 0.0,
                co2_sensitivity: 1.0,
                infiltration_factor: 1.0,
                root_beta: crate::soil::SoilLayers::default().root_beta,
                compaction_exposure: 1.0,
            };
            if land {
                let n = |key: &str| number(t, key, &name);
                p.kc_min = n("kc_min")?;
                p.kc_max = n("kc_max")?;
                p.lai_min = n("lai_min")?;
                p.lai_max = n("lai_max")?;
                p.lai_storage_mm = n("lai_storage_mm")?;
                p.wet_evap_ratio = n("wet_evap_ratio")?;
                p.root_depth_m = n("root_depth_m")?;
                p.albedo_free = n("albedo_free")?;
                p.albedo_snow = n("albedo_snow")?;
                p.melt_scale = n("melt_scale")?;
                p.impervious = n("impervious")?;
                p.co2_sensitivity = n("co2_sensitivity")?;
                // Layered-soil columns, optional so that older region tables still parse.
                if t.contains_key("infiltration_factor") {
                    p.infiltration_factor = n("infiltration_factor")?;
                }
                if t.contains_key("root_beta") {
                    p.root_beta = n("root_beta")?;
                }
                if t.contains_key("compaction_exposure") {
                    p.compaction_exposure = n("compaction_exposure")?;
                    if !(0.0..=1.0).contains(&p.compaction_exposure) {
                        return Err(format!(
                            "landcover table: class {name}: compaction_exposure not in 0..1"
                        ));
                    }
                }
                if p.infiltration_factor < 0.0 || !(0.0..1.0).contains(&p.root_beta) {
                    return Err(format!(
                        "landcover table: class {name}: infiltration_factor must be >= 0 and root_beta in 0..1"
                    ));
                }
                if p.root_depth_m <= 0.0 || p.melt_scale <= 0.0 {
                    return Err(format!(
                        "landcover table: class {name}: root depth and melt scale must be positive"
                    ));
                }
                if !(0.0..=1.0).contains(&p.impervious) {
                    return Err(format!(
                        "landcover table: class {name}: impervious not in 0..1"
                    ));
                }
            }
            if classes.iter().any(|c: &ClassParams| c.name == name) {
                return Err(format!("landcover table: duplicate class {name}"));
            }
            classes.push(p);
        }
        Ok(Self {
            classes,
            peak_doy: number(phenology, "peak_doy", "[phenology]")?,
            co2_reference_ppm: number(co2, "reference_ppm", "[co2]")?,
            co2_slope_per_ppm: number(co2, "slope_per_ppm", "[co2]")?,
        })
    }

    /// Names of the classes that run a land column, in table order.
    pub fn land_names(&self) -> Vec<&str> {
        self.classes
            .iter()
            .filter(|c| c.land)
            .map(|c| c.name.as_str())
            .collect()
    }

    /// The land classes, in table order.
    pub fn land_classes(&self) -> Vec<&ClassParams> {
        self.classes.iter().filter(|c| c.land).collect()
    }

    /// Group names in order of first appearance (all classes, land and other).
    pub fn groups(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in &self.classes {
            if !out.contains(&c.group) {
                out.push(c.group.clone());
            }
        }
        out
    }
}

/// Mapping of a dataset's codes to classes or groups: `code,name,class,weight` rows (the
/// `name` column is documentation; `weight` defaults to 1 and the weights of a code are
/// normalised to sum to 1). A target may name a class or a group.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeMap {
    pub targets: BTreeMap<u32, Vec<(String, f64)>>,
}

impl CodeMap {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut targets: BTreeMap<u32, Vec<(String, f64)>> = BTreeMap::new();
        let mut lines = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
        let header = lines.next().ok_or("code map: empty")?;
        let cols: Vec<&str> = header.split(',').map(str::trim).collect();
        let at = |name: &str| cols.iter().position(|c| *c == name);
        let (ic, it) = (
            at("code").ok_or("code map: needs a code column")?,
            at("class").ok_or("code map: needs a class column")?,
        );
        let iw = at("weight");
        for line in lines {
            // The name column may be quoted and contain commas: split from both ends.
            let parts = split_csv(line);
            let code: u32 = parts
                .get(ic)
                .and_then(|v| v.trim().parse().ok())
                .ok_or(format!("code map: bad code in {line:?}"))?;
            let class = parts
                .get(it)
                .ok_or(format!("code map: short row {line:?}"))?
                .trim();
            let weight = match iw {
                Some(i) => parts
                    .get(i)
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(1.0),
                None => 1.0,
            };
            targets
                .entry(code)
                .or_default()
                .push((class.to_string(), weight));
        }
        for list in targets.values_mut() {
            let total: f64 = list.iter().map(|(_, w)| w).sum();
            if total <= 0.0 {
                return Err("code map: weights must be positive".into());
            }
            for (_, w) in list.iter_mut() {
                *w /= total;
            }
        }
        Ok(Self { targets })
    }
}

/// Splits one CSV line with optional double-quoted fields.
fn split_csv(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = include_str!("../../../../regions/common/landcover.toml");

    #[test]
    fn the_common_table_parses_and_is_consistent() {
        let t = ClassTable::parse(COMMON).unwrap();
        assert!(t.land_names().len() >= 6);
        assert!(t.groups().contains(&"forest".to_string()));
        for c in t.land_classes() {
            assert!(c.kc_min > 0.0 && c.kc_max >= c.kc_min * 0.99, "{}", c.name);
            assert!(c.lai_max >= c.lai_min, "{}", c.name);
            assert!(c.albedo_snow > c.albedo_free, "{}", c.name);
        }
        // Forest has the deepest roots and the lowest snow albedo of the vegetated classes.
        let get = |n: &str| t.classes.iter().find(|c| c.name == n).unwrap().clone();
        assert!(get("forest_broadleaf").root_depth_m > get("grass").root_depth_m);
        assert!(get("forest_conifer").albedo_snow < get("grass").albedo_snow);
        assert!(get("built").impervious > 0.3);
    }

    #[test]
    fn peak_crop_coefficients_lie_in_the_fao56_table_ranges() {
        // FAO-56 (Allen et al. 1998) table 12, mid-season Kc: small grains 1.15, maize 1.20,
        // grazing pasture 0.85 to 1.05, coniferous trees 1.0, reed swamp 1.2.
        let t = ClassTable::parse(COMMON).unwrap();
        let kc = |n: &str| t.classes.iter().find(|c| c.name == n).unwrap().kc_max;
        assert!((kc("crop") - 1.15).abs() <= 0.1);
        assert!((0.85..=1.05).contains(&kc("grass")));
        assert!((kc("forest_conifer") - 1.0).abs() <= 0.05);
        assert!((kc("wetland") - 1.2).abs() <= 0.05);
    }

    #[test]
    fn code_map_normalises_weights_and_handles_quoted_names() {
        let m = CodeMap::parse(
            "code,name,class,weight\n1,\"a, b\",forest,1\n2,mix,crop,1\n2,mix,grass,3\n",
        )
        .unwrap();
        assert_eq!(m.targets[&1], vec![("forest".to_string(), 1.0)]);
        assert!((m.targets[&2][1].1 - 0.75).abs() < 1e-12);
    }

    #[test]
    fn unknown_kind_is_rejected() {
        let bad = COMMON.replacen(
            "group = \"grass\"\nkind = \"land\"",
            "group = \"grass\"\nkind = \"sea\"",
            1,
        );
        assert!(ClassTable::parse(&bad).is_err());
    }
}
