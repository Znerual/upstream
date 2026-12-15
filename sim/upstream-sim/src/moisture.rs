//! Land-atmosphere feedback through atmospheric moisture recycling.
//!
//! Evaporation from a land cell is carried by the wind and falls out as precipitation
//! downwind. Precomputed moisture-tracking footprints give the share of a source cell's
//! evaporation that precipitates in every target cell, per calendar month: the UTrack
//! climatology (Tuinenburg, Theeuwen and Staal 2020, Earth System Science Data 12,
//! 3177-3188, doi:10.5194/essd-12-3177-2020; data on PANGAEA, doi:10.1594/PANGAEA.912710,
//! CC BY 4.0), ERA5 2008-2017, Lagrangian tracking with 3-D parcels. This module turns a
//! change of evapotranspiration (from land-use change, in cells inside or outside the
//! region) into a change of precipitation in the target cells, monthly, with an uncertainty
//! band, and from there into a precipitation scale factor for a unit's forcing.
//!
//! Method: `dP[t] = response * sum_s f[s -> t] * dE[s]` in volumes, converted to mm with the
//! cell area. The footprints `f` sum to at most 1 over the targets kept (water that leaves the
//! domain or falls on ocean cells outside the stored window is not tracked), so the
//! moisture budget cannot be exceeded: `sum_t dP <= response * sum_s dE` for `response <= 1`.
//!
//! The `response` factor is the largest assumption and is not measured here. The tracking
//! assumes the moisture that was added to the air falls out like the air's ambient moisture
//! (a passive tracer: response 1, the upper bound set by the budget); in the real
//! atmosphere the change also alters stability, cloud and circulation, so the net rain change
//! can be smaller and in places of the opposite sign, and the regional-model literature finds
//! local rain effects of mid-latitude land-use change small and often within internal
//! variability. The defaults therefore give a central response of 0.5 with a band from 0 (no
//! net response) to 1 (passive tracer), see [`ResponseBand`]. Tracking uncertainty itself
//! (vertical mixing, resolution) is smaller than that band: Tuinenburg and Staal (2020,
//! Hydrology and Earth System Sciences 24, 2419-2435) find about 10 points of continental
//! recycling ratio and a few degrees of transport distance.
//!
//! Units: mm, m3, degrees.

use std::collections::BTreeMap;

/// Mean Earth radius, m.
const EARTH_RADIUS_M: f64 = 6_371_007.0;

/// Area of a cell with centre latitude `lat_deg` and square side `cell_deg`, m2.
pub fn cell_area_m2(lat_deg: f64, cell_deg: f64) -> f64 {
    let half = 0.5 * cell_deg;
    let (s0, s1) = (
        (lat_deg - half).to_radians().sin(),
        (lat_deg + half).to_radians().sin(),
    );
    // Cells reaching past a pole are clipped by the sine, never negative or zero-sized.
    EARTH_RADIUS_M * EARTH_RADIUS_M * cell_deg.to_radians() * (s1 - s0).abs().max(1e-9)
}

/// Share of the evaporation response that becomes net precipitation: low, central and high.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ResponseBand {
    pub low: f64,
    pub central: f64,
    pub high: f64,
}

impl Default for ResponseBand {
    fn default() -> Self {
        Self {
            low: 0.0,
            central: 0.5,
            high: 1.0,
        }
    }
}

/// A quantity with its uncertainty band.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Banded {
    pub low: f64,
    pub central: f64,
    pub high: f64,
}

/// One grid cell of the tracking data, by centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub lat: f64,
    pub lon: f64,
}

/// Source-to-target moisture flows per calendar month.
#[derive(Clone, Debug)]
pub struct MoistureLinks {
    pub cell_deg: f64,
    pub cells: Vec<Cell>,
    /// `flows[month][source cell]` = (target cell, share of the source's evaporation).
    flows: Vec<BTreeMap<usize, Vec<(usize, f64)>>>,
}

impl MoistureLinks {
    /// Parses `month,src_lat,src_lon,tgt_lat,tgt_lon,fraction` rows (months 1 to 12,
    /// centres in degrees); `cell_deg` is the grid spacing of the source data.
    pub fn parse(text: &str, cell_deg: f64) -> Result<Self, String> {
        let mut cells: Vec<Cell> = Vec::new();
        let mut index: BTreeMap<(i64, i64), usize> = BTreeMap::new();
        let key =
            |lat: f64, lon: f64| ((lat * 1000.0).round() as i64, (lon * 1000.0).round() as i64);
        let mut flows: Vec<BTreeMap<usize, Vec<(usize, f64)>>> = vec![BTreeMap::new(); 12];
        for line in text.lines().skip(1).filter(|l| !l.trim().is_empty()) {
            let p: Vec<f64> = line
                .split(',')
                .map(|v| v.trim().parse::<f64>())
                .collect::<Result<_, _>>()
                .map_err(|e| format!("moisture links: {e} in {line:?}"))?;
            if p.len() != 6 || !(1.0..=12.0).contains(&p[0]) {
                return Err(format!("moisture links: bad row {line:?}"));
            }
            let mut id = |lat: f64, lon: f64| -> usize {
                *index.entry(key(lat, lon)).or_insert_with(|| {
                    cells.push(Cell { lat, lon });
                    cells.len() - 1
                })
            };
            let (s, t) = (id(p[1], p[2]), id(p[3], p[4]));
            flows[p[0] as usize - 1]
                .entry(s)
                .or_default()
                .push((t, p[5]));
        }
        Ok(Self {
            cell_deg,
            cells,
            flows,
        })
    }

    /// Index of the cell with centre (lat, lon), if present.
    pub fn cell_index(&self, lat: f64, lon: f64) -> Option<usize> {
        self.cells
            .iter()
            .position(|c| (c.lat - lat).abs() < 1e-3 && (c.lon - lon).abs() < 1e-3)
    }

    /// Area of a cell, m2.
    pub fn area_m2(&self, cell: usize) -> f64 {
        cell_area_m2(self.cells[cell].lat, self.cell_deg)
    }

    /// Share of a source cell's evaporation that is tracked to some target in a month.
    pub fn tracked_share(&self, month: usize, source: usize) -> f64 {
        self.flows[month - 1]
            .get(&source)
            .map_or(0.0, |v| v.iter().map(|(_, f)| f).sum())
    }

    /// Share of a source cell's evaporation that falls into the listed target cells.
    pub fn share_into(&self, month: usize, source: usize, targets: &[usize]) -> f64 {
        self.flows[month - 1].get(&source).map_or(0.0, |v| {
            v.iter()
                .filter(|(t, _)| targets.contains(t))
                .map(|(_, f)| f)
                .sum()
        })
    }
}

/// Change of precipitation in the target cells caused by a change of evaporation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellEffect {
    /// Precipitation change per target cell, mm over the cell (low, central, high).
    pub delta_mm: BTreeMap<usize, Banded>,
    /// Evaporation change that was tracked, m3.
    pub delta_evap_m3: f64,
    /// Precipitation change summed over all target cells, m3 (central).
    pub delta_precip_m3: f64,
}

/// Converts evaporation changes `delta_evap_m3` (source cell to volume, m3 per month;
/// negative for less evaporation) into precipitation changes in the target cells.
pub fn precipitation_change(
    links: &MoistureLinks,
    month: usize,
    delta_evap_m3: &BTreeMap<usize, f64>,
    band: ResponseBand,
) -> CellEffect {
    let mut volume: BTreeMap<usize, f64> = BTreeMap::new();
    let mut tracked = 0.0;
    for (&source, &de) in delta_evap_m3 {
        if let Some(targets) = links.flows[month - 1].get(&source) {
            tracked += de;
            for &(t, f) in targets {
                *volume.entry(t).or_insert(0.0) += f * de;
            }
        }
    }
    let mut effect = CellEffect {
        delta_evap_m3: tracked,
        ..Default::default()
    };
    for (t, v) in volume {
        let area = links.area_m2(t);
        effect.delta_precip_m3 += band.central * v;
        effect.delta_mm.insert(
            t,
            Banded {
                low: band.low * v / area * 1000.0,
                central: band.central * v / area * 1000.0,
                high: band.high * v / area * 1000.0,
            },
        );
    }
    effect
}

/// Overlap of every unit with tracking cells: `[(cell, share of the unit's area)]`.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitCells(pub Vec<Vec<(usize, f64)>>);

impl UnitCells {
    /// Parses `unit,lat,lon,weight` rows (weights are normalised per unit).
    pub fn parse(text: &str, links: &MoistureLinks, units: usize) -> Result<Self, String> {
        let mut out: Vec<Vec<(usize, f64)>> = vec![Vec::new(); units];
        for line in text.lines().skip(1).filter(|l| !l.trim().is_empty()) {
            let p: Vec<&str> = line.split(',').map(str::trim).collect();
            if p.len() != 4 {
                return Err(format!("unit cells: bad row {line:?}"));
            }
            let (u, lat, lon, w): (usize, f64, f64, f64) = (
                p[0].parse().map_err(|_| "unit cells: bad unit")?,
                p[1].parse().map_err(|_| "unit cells: bad lat")?,
                p[2].parse().map_err(|_| "unit cells: bad lon")?,
                p[3].parse().map_err(|_| "unit cells: bad weight")?,
            );
            let cell = links.cell_index(lat, lon).ok_or(format!(
                "unit cells: cell ({lat}, {lon}) is not in the moisture links"
            ))?;
            if u < units {
                out[u].push((cell, w));
            }
        }
        for row in &mut out {
            let total: f64 = row.iter().map(|(_, w)| w).sum();
            if total > 0.0 {
                for (_, w) in row.iter_mut() {
                    *w /= total;
                }
            }
        }
        Ok(Self(out))
    }
}

/// Precipitation change at every unit from a change of evapotranspiration in the units
/// (`delta_et_mm[unit]`, mm over the unit in the month) and optionally in outside cells.
/// Returns per-unit precipitation changes in mm (low, central, high) and the cell effect.
/// A unit's change is the area-weighted mean of the cell changes it overlaps.
pub fn region_effect(
    links: &MoistureLinks,
    cells: &UnitCells,
    unit_area_km2: &[f64],
    month: usize,
    delta_et_mm: &[f64],
    outside_delta_evap_m3: &BTreeMap<usize, f64>,
    band: ResponseBand,
) -> (Vec<Banded>, CellEffect) {
    let mut source: BTreeMap<usize, f64> = outside_delta_evap_m3.clone();
    for ((u, row), area) in cells.0.iter().enumerate().zip(unit_area_km2) {
        let volume = delta_et_mm[u] * area * 1000.0;
        for &(cell, w) in row {
            *source.entry(cell).or_insert(0.0) += volume * w;
        }
    }
    let effect = precipitation_change(links, month, &source, band);
    let per_unit = cells
        .0
        .iter()
        .map(|row| {
            let mut b = Banded::default();
            for &(cell, w) in row {
                if let Some(d) = effect.delta_mm.get(&cell) {
                    b.low += w * d.low;
                    b.central += w * d.central;
                    b.high += w * d.high;
                }
            }
            b
        })
        .collect();
    (per_unit, effect)
}

/// Multiplier for a unit's daily precipitation in a month so that its monthly total changes
/// by `delta_mm` from the baseline `baseline_mm` (daily pattern kept); clamped to 0.5 to 1.5
/// and 1 when there is no baseline rain.
pub fn precipitation_scale(delta_mm: f64, baseline_mm: f64) -> f64 {
    if baseline_mm <= 1e-9 {
        1.0
    } else {
        (1.0 + delta_mm / baseline_mm).clamp(0.5, 1.5)
    }
}

/// Days in a calendar month of a non-leap year.
pub fn days_in_month(month: usize) -> f64 {
    const DAYS: [f64; 12] = [
        31.0, 28.0, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0,
    ];
    DAYS[month.clamp(1, 12) - 1]
}

/// Moisture-recycling feedback of a running model (the game, roadmap item 13): the change of
/// evapotranspiration caused by land-use change is followed day by day, and the precipitation of every
/// unit is scaled by the change it causes downwind.
///
/// Method: the daily change `dE[u]` (mm over unit `u`) enters a running mean with the time constant
/// `memory_days` (the moisture of a month's evaporation rains out within days to weeks; the running mean
/// also smooths the day-to-day noise of the tile evapotranspiration). The monthly evaporation change of a unit
/// is that mean times the days of the month; [`region_effect`] turns it into the precipitation change of
/// every unit for the month with the footprints of that calendar month, and [`precipitation_scale`] into a
/// multiplier of the unit's daily precipitation against its climatological precipitation of the month
/// (`clim_p_mm[month - 1][u]`, mm per month), so the monthly total changes by the effect and the
/// daily pattern stays. With a response band (low, central, high) the game applies the central value and
/// reports the band.
#[derive(Clone, Debug)]
pub struct Feedback {
    links: MoistureLinks,
    cells: UnitCells,
    area_km2: Vec<f64>,
    /// Climatological precipitation per calendar month and unit, mm per month.
    clim_p_mm: Vec<Vec<f64>>,
    /// Running mean of the evapotranspiration change per unit, mm per day.
    d_et_mm_day: Vec<f64>,
    pub band: ResponseBand,
    /// Time constant of the running mean, days.
    pub memory_days: f64,
}

impl Feedback {
    /// `clim_p_mm[month - 1][unit]`: mean monthly precipitation of every unit, mm.
    pub fn new(
        links: MoistureLinks,
        cells: UnitCells,
        area_km2: Vec<f64>,
        clim_p_mm: Vec<Vec<f64>>,
        band: ResponseBand,
        memory_days: f64,
    ) -> Self {
        let units = area_km2.len();
        assert_eq!(cells.0.len(), units, "one cell list per unit");
        assert_eq!(clim_p_mm.len(), 12, "twelve months of climatology");
        Self {
            links,
            cells,
            area_km2,
            clim_p_mm,
            d_et_mm_day: vec![0.0; units],
            band,
            memory_days: memory_days.max(1.0),
        }
    }

    /// Adds one day of evapotranspiration change per unit, mm over the unit.
    pub fn record_day(&mut self, d_et_mm: &[f64]) {
        let k = 1.0 / self.memory_days;
        for (m, d) in self.d_et_mm_day.iter_mut().zip(d_et_mm) {
            *m += k * (d - *m);
        }
    }

    /// Running mean of the evapotranspiration change per unit, mm per day.
    pub fn d_et_mm_day(&self) -> &[f64] {
        &self.d_et_mm_day
    }

    /// True when some unit carries an evapotranspiration change.
    pub fn active(&self) -> bool {
        self.d_et_mm_day.iter().any(|d| d.abs() > 1e-9)
    }

    /// Precipitation change of every unit in calendar month `month`, mm per month (low, central, high),
    /// and the evaporation change that was tracked, m3 per month.
    pub fn monthly_change(&self, month: usize) -> (Vec<Banded>, f64) {
        let days = days_in_month(month);
        let d_et: Vec<f64> = self.d_et_mm_day.iter().map(|d| d * days).collect();
        let (units, effect) = region_effect(
            &self.links,
            &self.cells,
            &self.area_km2,
            month,
            &d_et,
            &BTreeMap::new(),
            self.band,
        );
        (units, effect.delta_evap_m3)
    }

    /// Multipliers of the daily precipitation of every unit in calendar month `month` (central response).
    pub fn scales(&self, month: usize) -> Vec<f64> {
        let (units, _) = self.monthly_change(month);
        units
            .iter()
            .zip(&self.clim_p_mm[month.clamp(1, 12) - 1])
            .map(|(b, &p)| precipitation_scale(b.central, p))
            .collect()
    }
}

crate::snapshot! { Feedback {
    saved { d_et_mm_day: Vec<f64>, band: ResponseBand, memory_days: f64 }
    fixed { links, cells, area_km2, clim_p_mm }
} }

#[cfg(test)]
mod tests {
    use super::*;

    /// Three cells in a row: A (source, inside), B (downwind, inside), C (downwind, outside).
    fn links() -> MoistureLinks {
        let csv = "month,src_lat,src_lon,tgt_lat,tgt_lon,fraction\n\
                   1,47.5,14.5,47.5,14.5,0.05\n\
                   1,47.5,14.5,47.5,15.5,0.10\n\
                   1,47.5,14.5,47.5,16.5,0.25\n\
                   2,47.5,14.5,47.5,15.5,0.40\n";
        MoistureLinks::parse(csv, 1.0).unwrap()
    }

    #[test]
    fn cell_area_matches_the_sphere() {
        // 1 degree at the equator: about 12,364 km2; at 60 N about half of it.
        let eq = cell_area_m2(0.0, 1.0) / 1e6;
        assert!((eq - 12_364.0).abs() < 30.0, "{eq}");
        let n60 = cell_area_m2(60.0, 1.0) / 1e6;
        assert!((n60 / eq - 0.5).abs() < 0.01);
    }

    #[test]
    fn precipitation_change_conserves_the_moisture_budget() {
        let l = links();
        let a = l.cell_index(47.5, 14.5).unwrap();
        let de = BTreeMap::from([(a, 2.0e6)]);
        let band = ResponseBand {
            low: 0.0,
            central: 1.0,
            high: 1.0,
        };
        let e = precipitation_change(&l, 1, &de, band);
        // Tracked fractions sum to 0.4: 0.4 of the extra evaporation rains out downwind.
        assert!((e.delta_precip_m3 - 0.4 * 2.0e6).abs() < 1e-6);
        let by_cell: f64 = e
            .delta_mm
            .iter()
            .map(|(&c, d)| d.central / 1000.0 * l.area_m2(c))
            .sum();
        assert!((by_cell - e.delta_precip_m3).abs() < 1e-3);
        assert!(e.delta_precip_m3 <= 2.0e6);
        // The band scales linearly; the low response gives nothing.
        let half = precipitation_change(&l, 1, &de, ResponseBand::default());
        assert!((half.delta_precip_m3 - 0.5 * e.delta_precip_m3).abs() < 1e-6);
        assert!(
            half.delta_mm
                .values()
                .all(|d| d.low == 0.0 && d.high > d.central)
        );
        // Opposite change of evaporation reverses the sign.
        let less = precipitation_change(&l, 1, &BTreeMap::from([(a, -2.0e6)]), band);
        assert!((less.delta_precip_m3 + e.delta_precip_m3).abs() < 1e-6);
    }

    #[test]
    fn region_effect_moves_water_from_units_to_cells_and_back() {
        let l = links();
        let uc = UnitCells::parse(
            "unit,lat,lon,weight\n0,47.5,14.5,1\n1,47.5,15.5,0.5\n1,47.5,14.5,0.5\n",
            &l,
            2,
        )
        .unwrap();
        let area = [100.0, 100.0];
        // Unit 0 loses 20 mm of ET in January.
        let (units, effect) = region_effect(
            &l,
            &uc,
            &area,
            1,
            &[-20.0, 0.0],
            &BTreeMap::new(),
            ResponseBand {
                low: 1.0,
                central: 1.0,
                high: 1.0,
            },
        );
        let lost = 20.0 * 100.0 * 1000.0;
        assert!((effect.delta_evap_m3 + lost).abs() < 1e-6);
        assert!((effect.delta_precip_m3 + 0.4 * lost).abs() < 1e-3);
        // Both units get a (small, negative) change; unit 1 overlaps two cells.
        assert!(units[0].central < 0.0 && units[1].central < 0.0);
        // The cell is 1 degree wide (about 8,000 km2), so the effect is a fraction of a mm.
        assert!(units[0].central > -1.0);
    }

    #[test]
    fn precipitation_scale_keeps_the_monthly_total() {
        let daily = [0.0, 5.0, 10.0, 0.0, 15.0];
        let total: f64 = daily.iter().sum();
        let s = precipitation_scale(3.0, total);
        let scaled: f64 = daily.iter().map(|d| d * s).sum();
        assert!((scaled - (total + 3.0)).abs() < 1e-9);
        assert_eq!(precipitation_scale(5.0, 0.0), 1.0);
        assert_eq!(precipitation_scale(-1e6, 10.0), 0.5);
    }

    #[test]
    fn unknown_cell_is_reported() {
        assert!(UnitCells::parse("unit,lat,lon,weight\n0,10.5,10.5,1\n", &links(), 1).is_err());
    }

    /// Afforestation (more evapotranspiration) in unit 0 raises the precipitation of the downwind unit 1
    /// and of unit 0 itself; the monthly volume never exceeds the response times the tracked evaporation
    /// change, and the multiplier reproduces the monthly change against the climatology.
    #[test]
    fn feedback_moves_rain_downwind_with_the_sign_of_the_change() {
        let l = links();
        let uc =
            UnitCells::parse("unit,lat,lon,weight\n0,47.5,14.5,1\n1,47.5,15.5,1\n", &l, 2).unwrap();
        let area = vec![100.0, 100.0];
        let clim = vec![vec![60.0, 60.0]; 12];
        let mut f = Feedback::new(l, uc, area.clone(), clim, ResponseBand::default(), 30.0);
        assert!(!f.active());
        assert_eq!(f.scales(1), vec![1.0, 1.0]);
        // One mm per day more evapotranspiration in unit 0, held for a year: the running mean reaches it.
        for _ in 0..365 {
            f.record_day(&[1.0, 0.0]);
        }
        assert!((f.d_et_mm_day()[0] - 1.0).abs() < 1e-4);
        let (units, tracked) = f.monthly_change(1);
        assert!(units[0].central > 0.0 && units[1].central > 0.0);
        assert!(units[0].low == 0.0 && units[1].high > units[1].central);
        // Budget: rain volume of the units (central) at most half the tracked evaporation (response 0.5).
        let volume: f64 = units
            .iter()
            .zip(&area)
            .map(|(b, a)| b.central * a * 1000.0)
            .sum();
        assert!(tracked > 0.0 && volume <= 0.5 * tracked + 1e-6);
        // The effect is small at this scale: one 100 km2 unit in a 1 degree cell (about 8,300 km2).
        assert!(units[1].central < 0.1, "{}", units[1].central);
        let s = f.scales(1);
        assert!(s[1] > 1.0 && ((s[1] - 1.0) * 60.0 - units[1].central).abs() < 1e-12);
        // Deforestation reverses the sign.
        for _ in 0..365 {
            f.record_day(&[-1.0, 0.0]);
        }
        let (back, _) = f.monthly_change(1);
        assert!(back[1].central < 0.0);
        assert!(f.scales(1)[1] < 1.0);
    }
}
