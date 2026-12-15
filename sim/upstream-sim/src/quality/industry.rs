//! Industrial point sources: reported direct releases to water of industrial facilities.
//!
//! Source of the data: the EEA Industrial Reporting database (IED and E-PRTR, CC BY 4.0),
//! converted by `pipeline/eprtr_convert.py` and assigned to unit catchments by
//! `pipeline/loads_industry_eprtr.py`. A row is one facility, pollutant and reporting year:
//! `facility, unit, pollutant, year, kg_yr, accidental_kg` (more columns are ignored).
//!
//! Only direct releases to water are in the table. Water sent to a municipal treatment plant
//! (E-PRTR "transfers") and the municipal plants themselves (activity 5(f)) are excluded by the
//! converter, so nothing is counted twice with the HydroWASTE plants of [`super::sources`].
//!
//! Mapping to the constituents of the model (all assumptions are stated in the constants):
//! - `tn` (total nitrogen, kg N) to `Loads::n_g`, `tp` (total phosphorus, kg P) to `p_g`,
//!   `chloride` (kg Cl) to `tds_g` (dissolved solids, conservative).
//! - Oxygen demand: BOD5 is taken as [`BOD_PER_COD`] of the chemical oxygen demand (`cod`); a
//!   facility that reports only total organic carbon (`toc`) gets [`BOD_PER_TOC`] of it. A
//!   facility reporting both uses COD (no double counting). Both ratios are generic ranges for
//!   industrial effluent and not calibrated: the BOD5/COD ratio of untreated industrial waste
//!   water spans about 0.2 to 0.7 and that of treated effluent is lower (Metcalf and Eddy,
//!   Wastewater Engineering, 5th ed., tables 3-12 and 3-13; textbook ranges, not retrieved
//!   from the book itself), so 0.4 is a mid-range value.
//! - Faecal coliforms are not reported. Heavy metals and the other pollutants are not
//!   constituents of the model; they stay in the table for the inspector and are ignored here.
//!
//! Accidental releases are one-off events, not the standing load: the accidental part of every
//! row is removed from the load, `max(kg_yr - accidental_kg, 0)`.
//!
//! **Years without a report (back-cast).** The register starts in 2007, the model runs from
//! earlier years. For a facility and pollutant the annual series of reported years is
//! extended as follows, and every value that is not a reported one is marked *estimated*:
//! - between two reported years: linear interpolation;
//! - before the first reported year: the first reported value is held constant. This is a
//!   deliberate assumption: no sector output history is used, so the earlier years of a
//!   declining industry (the usual case for nutrient and oxygen demand releases in Europe) are
//!   underestimated and those of a growing one overestimated;
//! - after the last reported year: the last value held constant.
//!
//! Units: kg per year in the table, g per day in [`Loads`] (a constant over the year).

use std::collections::BTreeMap;

use super::loads::{Emission, Loads};

/// BOD5 per unit of chemical oxygen demand (assumed, see the module documentation).
pub const BOD_PER_COD: f64 = 0.4;
/// BOD5 per unit of total organic carbon (assumed: COD is about 3 times TOC, then `BOD_PER_COD`).
pub const BOD_PER_TOC: f64 = 1.2;

/// One row of the table of industrial releases to water.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Release {
    pub facility: String,
    /// Unit catchment the facility discharges into.
    pub unit: usize,
    /// Pollutant code of `eprtr_convert.py`: `tn`, `tp`, `toc`, `cod`, `chloride`, metals.
    pub pollutant: String,
    pub year: i32,
    /// Total reported quantity of the year, kg.
    pub kg_yr: f64,
    /// Accidental part of `kg_yr`, kg.
    pub accidental_kg: f64,
}

/// Splits one CSV line (comma separated, `"` quotes, `""` for a quote inside).
fn split_line(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Parses the table of releases. A missing `unit` column (the region table before the
/// assignment to units) gives unit 0; a missing `accidental_kg` column counts as no accident.
pub fn parse_csv(text: &str) -> Result<Vec<Release>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = split_line(lines.next().ok_or("industry releases: empty table")?);
    let col = |name: &str| header.iter().position(|h| h.trim() == name);
    let need = |name: &str| col(name).ok_or_else(|| format!("industry releases: no column {name}"));
    let (c_fac, c_pol, c_year, c_kg) = (
        need("facility")?,
        need("pollutant")?,
        need("year")?,
        need("kg_yr")?,
    );
    let (c_unit, c_acc) = (col("unit"), col("accidental_kg"));
    let mut out = Vec::new();
    for (i, line) in lines.enumerate() {
        let f = split_line(line);
        let num = |c: usize| -> Result<f64, String> {
            f.get(c)
                .and_then(|s| s.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("industry releases: bad number in row {}", i + 2))
        };
        out.push(Release {
            facility: f.get(c_fac).cloned().unwrap_or_default(),
            unit: c_unit.map_or(Ok(0.0), num)? as usize,
            pollutant: f.get(c_pol).cloned().unwrap_or_default(),
            year: num(c_year)? as i32,
            kg_yr: num(c_kg)?.max(0.0),
            accidental_kg: c_acc.map_or(Ok(0.0), num)?.max(0.0),
        });
    }
    Ok(out)
}

/// Load of one facility in a year.
#[derive(Clone, Debug, PartialEq)]
pub struct FacilityLoad {
    pub facility: String,
    pub unit: usize,
    /// Constant load of the year (g per day).
    pub loads: Loads,
    /// Annual load, kg per year: oxygen demand as BOD, nitrogen, phosphorus, chloride.
    pub kg_yr: [f64; 4],
    /// True if any pollutant of the facility is not a reported value of that year (see the
    /// back-cast rules in the module documentation).
    pub estimated: bool,
}

impl FacilityLoad {
    /// Population equivalent of the load: the number of persons whose domestic wastewater
    /// (`emission`, per person and day) would carry the same oxygen demand, nitrogen or
    /// phosphorus, whichever is largest. A size measure for the map, not a load.
    pub fn population_equivalent(&self, emission: &Emission) -> f64 {
        let per = |load: f64, each: f64| if each > 0.0 { load / each } else { 0.0 };
        per(self.loads.bod_g, emission.bod_g)
            .max(per(self.loads.n_g, emission.n_g))
            .max(per(self.loads.p_g, emission.p_g))
    }
}

/// Latest reporting year of the table (0 for an empty table).
pub fn latest_year(releases: &[Release]) -> i32 {
    releases.iter().map(|r| r.year).max().unwrap_or(0)
}

/// Standing annual quantity (kg) of a series `(year, kg)` sorted by year at `year`, and whether
/// it is estimated (not a reported year).
fn series_at(points: &[(i32, f64)], year: i32) -> Option<(f64, bool)> {
    let (first, last) = (points.first()?, points.last()?);
    if let Some(p) = points.iter().find(|p| p.0 == year) {
        return Some((p.1, false));
    }
    if year < first.0 {
        return Some((first.1, true));
    }
    if year > last.0 {
        return Some((last.1, true));
    }
    let hi = points.iter().position(|p| p.0 > year)?;
    let (a, b) = (points[hi - 1], points[hi]);
    let t = f64::from(year - a.0) / f64::from(b.0 - a.0);
    Some((a.1 + t * (b.1 - a.1), true))
}

/// Loads of every facility in `year`, sorted by facility id. Facilities without a pollutant of
/// the model (only metals, say) are left out.
pub fn facility_loads(releases: &[Release], year: i32) -> Vec<FacilityLoad> {
    // facility -> (unit, pollutant -> (year -> standing kg))
    type Series = BTreeMap<String, BTreeMap<i32, f64>>;
    let mut by_facility: BTreeMap<&str, (usize, Series)> = BTreeMap::new();
    for r in releases {
        let entry = by_facility
            .entry(r.facility.as_str())
            .or_insert_with(|| (r.unit, Series::new()));
        *entry
            .1
            .entry(r.pollutant.clone())
            .or_default()
            .entry(r.year)
            .or_insert(0.0) += (r.kg_yr - r.accidental_kg).max(0.0);
    }
    let mut out = Vec::new();
    for (facility, (unit, series)) in by_facility {
        let mut estimated = false;
        let mut value = |pollutant: &str| -> Option<f64> {
            let pts: Vec<(i32, f64)> = series
                .get(pollutant)?
                .iter()
                .map(|(y, v)| (*y, *v))
                .collect();
            let (v, est) = series_at(&pts, year)?;
            estimated |= est;
            Some(v)
        };
        let bod = match value("cod") {
            Some(cod) => Some(cod * BOD_PER_COD),
            None => value("toc").map(|toc| toc * BOD_PER_TOC),
        };
        let (n, p, cl) = (value("tn"), value("tp"), value("chloride"));
        if bod.is_none() && n.is_none() && p.is_none() && cl.is_none() {
            continue;
        }
        let kg = [
            bod.unwrap_or(0.0),
            n.unwrap_or(0.0),
            p.unwrap_or(0.0),
            cl.unwrap_or(0.0),
        ];
        let g_day = |k: f64| k * 1000.0 / 365.0;
        out.push(FacilityLoad {
            facility: facility.to_string(),
            unit,
            loads: Loads {
                bod_g: g_day(kg[0]),
                n_g: g_day(kg[1]),
                p_g: g_day(kg[2]),
                tds_g: g_day(kg[3]),
                ..Loads::default()
            },
            kg_yr: kg,
            estimated,
        });
    }
    out
}

/// Industrial load per unit catchment in `year` (g per day), `units` entries.
pub fn unit_loads(releases: &[Release], year: i32, units: usize) -> Vec<Loads> {
    let mut out = vec![Loads::default(); units];
    for f in facility_loads(releases, year) {
        if f.unit < units {
            out[f.unit] += f.loads;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "facility,name,unit,pollutant,year,kg_yr,accidental_kg\n\
        A,\"Mill, Test\",1,tn,2010,3650,0\n\
        A,\"Mill, Test\",1,tn,2020,7300,0\n\
        A,\"Mill, Test\",1,cod,2020,10000,0\n\
        A,\"Mill, Test\",1,toc,2020,99999,0\n\
        A,\"Mill, Test\",1,zn,2020,50,0\n\
        B,Dairy,2,toc,2020,1000,200\n\
        C,Metal only,1,zn,2020,5,0\n";

    #[test]
    fn parses_quoted_fields_and_rows() {
        let r = parse_csv(TABLE).unwrap();
        assert_eq!(r.len(), 7);
        assert_eq!(r[0].facility, "A");
        assert_eq!(r[5].accidental_kg, 200.0);
        assert!(parse_csv("facility,unit\nA,1\n").is_err());
    }

    #[test]
    fn reported_year_is_exact_and_not_estimated() {
        let f = facility_loads(&parse_csv(TABLE).unwrap(), 2020);
        let a = f.iter().find(|f| f.facility == "A").unwrap();
        assert!((a.loads.n_g - 7300.0 * 1000.0 / 365.0).abs() < 1e-9);
        // COD wins over TOC: 0.4 of 10 000 kg, not 1.2 of 99 999 kg.
        assert!((a.kg_yr[0] - 4000.0).abs() < 1e-9);
        assert!(!a.estimated);
    }

    #[test]
    fn back_cast_interpolates_and_holds_constant_and_flags_estimates() {
        let r = parse_csv(TABLE).unwrap();
        let n_kg = |y: i32| {
            let f = facility_loads(&r, y);
            let a = f.iter().find(|f| f.facility == "A").unwrap().clone();
            (a.kg_yr[1], a.estimated)
        };
        assert_eq!(n_kg(2015), (5475.0, true)); // halfway between 3650 and 7300
        let before = facility_loads(&r, 1995);
        let a = before.iter().find(|f| f.facility == "A").unwrap();
        assert_eq!(a.kg_yr[1], 3650.0); // first reported value held
        assert!(a.estimated);
        assert_eq!(n_kg(2030), (7300.0, true));
    }

    #[test]
    fn accidental_part_is_not_standing_load_and_toc_is_the_fallback() {
        let f = facility_loads(&parse_csv(TABLE).unwrap(), 2020);
        let b = f.iter().find(|f| f.facility == "B").unwrap();
        assert!((b.kg_yr[0] - 800.0 * BOD_PER_TOC).abs() < 1e-9);
        assert_eq!(b.unit, 2);
    }

    #[test]
    fn population_equivalent_takes_the_largest_of_bod_n_p() {
        let f = facility_loads(&parse_csv(TABLE).unwrap(), 2020);
        let a = f.iter().find(|f| f.facility == "A").unwrap();
        let e = Emission::default();
        // BOD 4000 kg/yr = 10.96 kg/day / 0.06 kg = 182 persons; N 7300 kg/yr = 20 kg/day / 0.011.
        let pe = a.population_equivalent(&e);
        assert!((pe - 20_000.0 / 11.0).abs() < 1e-6);
        assert_eq!(latest_year(&parse_csv(TABLE).unwrap()), 2020);
    }

    #[test]
    fn metals_only_facility_has_no_load_and_units_add_up() {
        let r = parse_csv(TABLE).unwrap();
        let f = facility_loads(&r, 2020);
        assert!(f.iter().all(|f| f.facility != "C"));
        let units = unit_loads(&r, 2020, 3);
        assert_eq!(units[1].n_g, f[0].loads.n_g);
        assert!(units[0].bod_g == 0.0 && units[2].bod_g > 0.0);
        assert!(units.iter().all(Loads::is_valid));
    }
}
