//! The season's simulation summary that the society module consumes, and a builder that fills
//! it from the daily outputs of `upstream-sim` (`BasinDay::allocation`, `quality::health`).
//!
//! Volumes are m3 per season, people are persons. The adapter decides how the sim's nodes map
//! to roles (capital, rural) through [`NodeRoles`].

use crate::data::PerSector;
use crate::economy2::transport::closures::Triggers;
use upstream_sim::quality::health::Outcome;
use upstream_sim::water_use::allocate::{Allocation, ClaimResult, Sector, ShortageReason};

/// Kind of a shortage reason (the payload of `ShortageReason` dropped).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum ReasonKind {
    PermitCap,
    NoSupply,
    SourceDry,
    EnvironmentalFlow,
    SourceCapacity,
    SourceShared,
    OutrankedAtSource,
    LinkCapacity,
    TreatmentCapacity,
    PowerOutage,
}

impl ReasonKind {
    pub fn of(r: &ShortageReason) -> ReasonKind {
        match r {
            ShortageReason::PermitCap { .. } => ReasonKind::PermitCap,
            ShortageReason::NoSupply => ReasonKind::NoSupply,
            ShortageReason::SourceDry { .. } => ReasonKind::SourceDry,
            ShortageReason::EnvironmentalFlow { .. } => ReasonKind::EnvironmentalFlow,
            ShortageReason::SourceCapacity { .. } => ReasonKind::SourceCapacity,
            ShortageReason::SourceShared { .. } => ReasonKind::SourceShared,
            ShortageReason::OutrankedAtSource { .. } => ReasonKind::OutrankedAtSource,
            ShortageReason::LinkCapacity { .. } => ReasonKind::LinkCapacity,
            ShortageReason::TreatmentCapacity => ReasonKind::TreatmentCapacity,
            ShortageReason::PowerOutage => ReasonKind::PowerOutage,
        }
    }
}

/// Shortage volume attributed to one reason (a claim with several reasons splits equally).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReasonVolume {
    pub sector: Sector,
    pub kind: ReasonKind,
    pub shortage_m3: f64,
}

/// What the capital's supply looks like (Day Zero rule).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CapitalSupply {
    pub requested_m3: f64,
    pub delivered_m3: f64,
    /// Water that can still be released to the capital (reservoir plus usable groundwater), m3.
    pub reserve_m3: f64,
    /// The part of the shortage for which the water was not there (a source dry, the
    /// environmental flow, the water used by claims sharing the source or ranking higher), m3;
    /// a shortage of intake, pipe or treatment capacity is not Day Zero.
    pub water_shortage_m3: f64,
}

impl ReasonKind {
    /// Whether the shortage means the water ran out (not a missing capacity or permit).
    pub fn is_water(self) -> bool {
        matches!(
            self,
            ReasonKind::SourceDry
                | ReasonKind::EnvironmentalFlow
                | ReasonKind::SourceShared
                | ReasonKind::OutrankedAtSource
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HealthSummary {
    /// Diarrhoea episodes in the season.
    pub cases: f64,
    pub deaths: f64,
    /// People-weighted relative risk against the baseline (1 = baseline).
    pub relative_risk: f64,
    /// Share of the population with drinking water meeting the guidelines, 0 to 1.
    pub safe_share: f64,
    /// Cholera cases (severe) and deaths of the season; included in `cases` and `deaths`.
    pub cholera_cases: f64,
    pub cholera_deaths: f64,
    /// The country has health surveillance (case counts are known, not only deaths).
    pub surveillance: bool,
}

/// Observation of one border at the end of the season. Which fields the player may read is
/// decided by monitoring (`diplomacy::observable_by_player`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BorderObs {
    pub neighbour: String,
    /// Mean flow from the neighbour into the country, m3/s, and its natural (unregulated)
    /// counterpart.
    pub flow_in_m3s: f64,
    pub natural_in_m3s: f64,
    /// Mean flow from the country to the neighbour and its natural counterpart.
    pub flow_out_m3s: f64,
    pub natural_out_m3s: f64,
    /// Pollution index of the water entering and leaving (same unit as the treaty limit).
    pub pollution_in: f64,
    pub pollution_out: f64,
    /// Share of the joint reservoir's release that went to the partner.
    pub joint_release_share: f64,
    /// The player measured the flow, or the pollution, of the rivers entering from the neighbour
    /// (own stations at the border), so that it knows whether the neighbour keeps its word.
    #[serde(default)]
    pub flow_measured: bool,
    #[serde(default)]
    pub quality_measured: bool,
}

/// Distribution of the annual maximum daily flow of a river reach, m3/s: the generalized
/// extreme value distribution in the parameterisation of Hosking (1990, Journal of the Royal
/// Statistical Society B 52, 105-124; Hosking and Wallis 1997, Regional Frequency Analysis,
/// Cambridge University Press, appendix A.8): `F(x) = exp(-(1 - k (x - loc) / scale)^(1/k))`,
/// with the Gumbel distribution (EV1) for `shape` k = 0. A negative shape gives the heavy
/// upper tail of small, flashy catchments.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FloodFrequency {
    /// Location, m3/s (the mode of the Gumbel case).
    pub loc: f64,
    /// Scale, m3/s.
    pub scale: f64,
    /// Shape k (Hosking's sign: k < 0 heavy tail, k = 0 Gumbel, k > 0 bounded).
    pub shape: f64,
}

/// L-moments of a sample (Hosking 1990): `(l1, l2, t3)` from the unbiased probability-weighted
/// moments b0, b1, b2 of the sorted sample; `None` below three values.
pub fn l_moments(sample: &[f64]) -> Option<(f64, f64, f64)> {
    let n = sample.len();
    if n < 3 {
        return None;
    }
    let mut x = sample.to_vec();
    x.sort_by(f64::total_cmp);
    let nf = n as f64;
    let (mut b0, mut b1, mut b2) = (0.0, 0.0, 0.0);
    for (j, v) in x.iter().enumerate() {
        let j = j as f64; // 0-based rank
        b0 += v;
        b1 += v * j / (nf - 1.0);
        b2 += v * j * (j - 1.0) / ((nf - 1.0) * (nf - 2.0));
    }
    let (b0, b1, b2) = (b0 / nf, b1 / nf, b2 / nf);
    let l1 = b0;
    let l2 = 2.0 * b1 - b0;
    let l3 = 6.0 * b2 - 6.0 * b1 + b0;
    (l2 > 0.0).then_some((l1, l2, l3 / l2))
}

/// Gamma function for the positive arguments of the GEV fit (Lanczos approximation, g = 7,
/// nine coefficients; relative error below 1e-13).
fn gamma(x: f64) -> f64 {
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

/// GEV shape k from the L-skewness t3 (Hosking, Wallis and Wood 1985, eq. 14: `k = 7.8590 c +
/// 2.9554 c^2`, `c = 2 / (3 + t3) - ln 2 / ln 3`; accurate to 9e-4 for -0.5 < t3 < 0.5).
pub fn gev_shape_from_t3(t3: f64) -> f64 {
    let c = 2.0 / (3.0 + t3) - std::f64::consts::LN_2 / 3f64.ln();
    7.8590 * c + 2.9554 * c * c
}

impl FloodFrequency {
    /// The Gumbel distribution (shape 0).
    pub fn gumbel(loc: f64, scale: f64) -> FloodFrequency {
        FloodFrequency {
            loc,
            scale,
            shape: 0.0,
        }
    }

    /// Gumbel fit by the method of moments (scale `s sqrt(6) / pi`, location `mean - 0.5772
    /// scale`; Gumbel 1958, e.g. Chow, Maidment and Mays 1988, eq. 12.2.2). Needs two maxima
    /// or more.
    pub fn fit_moments(maxima: &[f64]) -> Option<FloodFrequency> {
        let n = maxima.len();
        if n < 2 {
            return None;
        }
        let mean = maxima.iter().sum::<f64>() / n as f64;
        let var = maxima.iter().map(|q| (q - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
        let scale = var.sqrt() * 6f64.sqrt() / std::f64::consts::PI;
        (scale > 0.0).then_some(FloodFrequency::gumbel(
            mean - std::f64::consts::EULER_GAMMA * scale,
            scale,
        ))
    }

    /// GEV fit by L-moments with the shape `k` given (a regional shape, Hosking and Wallis 1997,
    /// index-flood procedure): scale `l2 k / ((1 - 2^-k) Gamma(1 + k))`, location
    /// `l1 - scale (1 - Gamma(1 + k)) / k` (Gumbel for k = 0: scale `l2 / ln 2`, location
    /// `l1 - 0.5772 scale`). `None` below three maxima or without spread.
    pub fn fit_l_moments(maxima: &[f64], shape: f64) -> Option<FloodFrequency> {
        let (l1, l2, _) = l_moments(maxima)?;
        let k = shape.clamp(-0.45, 0.45);
        if k.abs() < 1e-6 {
            let scale = l2 / std::f64::consts::LN_2;
            return Some(FloodFrequency::gumbel(
                l1 - std::f64::consts::EULER_GAMMA * scale,
                scale,
            ));
        }
        let g = gamma(1.0 + k);
        let scale = l2 * k / ((1.0 - 2f64.powf(-k)) * g);
        (scale > 0.0).then_some(FloodFrequency {
            loc: l1 - scale * (1.0 - g) / k,
            scale,
            shape: k,
        })
    }

    /// Flow with return period `years` (exceeded on average once in `years` years).
    pub fn quantile(&self, years: f64) -> f64 {
        let p = 1.0 - 1.0 / years.max(1.000_001);
        let y = -p.ln();
        if self.shape.abs() < 1e-9 {
            self.loc - self.scale * y.ln()
        } else {
            self.loc + self.scale * (1.0 - y.powf(self.shape)) / self.shape
        }
    }

    /// Return period of the flow `q`, years (at least 1; infinite above the upper bound of a
    /// bounded distribution).
    pub fn return_period(&self, q: f64) -> f64 {
        if self.scale <= 0.0 {
            return 1.0;
        }
        let z = (q - self.loc) / self.scale;
        let y = if self.shape.abs() < 1e-9 {
            -z
        } else {
            let arg = 1.0 - self.shape * z;
            if arg <= 0.0 {
                return if self.shape > 0.0 { f64::INFINITY } else { 1.0 };
            }
            arg.ln() / self.shape
        };
        let cdf = (-y.exp()).exp();
        if cdf >= 1.0 {
            f64::INFINITY
        } else {
            (1.0 / (1.0 - cdf)).max(1.0)
        }
    }

    /// Mean annual maximum, m3/s (`loc + 0.5772 scale` for Gumbel; `loc + scale (1 -
    /// Gamma(1 + k)) / k` for the GEV).
    pub fn mean(&self) -> f64 {
        if self.shape.abs() < 1e-9 {
            self.loc + std::f64::consts::EULER_GAMMA * self.scale
        } else {
            self.loc + self.scale * (1.0 - gamma(1.0 + self.shape)) / self.shape
        }
    }

    /// The distribution with every flow multiplied by `factor` (index-flood transfer to a reach
    /// of another area: `factor = (A / A_gauge)^b`).
    pub fn scaled(&self, factor: f64) -> FloodFrequency {
        FloodFrequency {
            loc: self.loc * factor,
            scale: self.scale * factor,
            shape: self.shape,
        }
    }
}

#[cfg(test)]
mod flood_frequency_tests {
    use super::*;

    #[test]
    fn gamma_matches_known_values() {
        assert!((gamma(1.0) - 1.0).abs() < 1e-12);
        assert!((gamma(5.0) - 24.0).abs() < 1e-10);
        assert!((gamma(0.5) - std::f64::consts::PI.sqrt()).abs() < 1e-12);
        assert!((gamma(1.2) - 0.918_168_742_399_761).abs() < 1e-12);
    }

    #[test]
    fn l_moments_of_a_known_sample() {
        // Uniform order statistics: l2 = (max - min) / 6 for 0..n equally spaced? Check with a
        // small sample against the definitions directly.
        let (l1, l2, t3) = l_moments(&[1.0, 2.0, 3.0, 4.0, 10.0]).unwrap();
        assert!((l1 - 4.0).abs() < 1e-12);
        // l2 = 1/2 E|X1 - X2| over pairs: mean absolute difference 4.0 / 2.
        assert!((l2 - 2.0).abs() < 1e-12);
        assert!(t3 > 0.0);
    }

    #[test]
    fn gev_quantile_and_return_period_invert_each_other() {
        for shape in [-0.3, -0.1, 0.0, 0.1] {
            let g = FloodFrequency {
                loc: 50.0,
                scale: 20.0,
                shape,
            };
            for t in [2.0, 10.0, 100.0, 300.0] {
                let q = g.quantile(t);
                assert!((g.return_period(q) - t).abs() / t < 1e-9, "{shape} {t}");
            }
        }
    }

    #[test]
    fn l_moment_fit_recovers_a_gev_sample() {
        // The quantiles of a GEV at plotting positions have the same L-moments as the
        // distribution (to sampling error): the fit with the true shape recovers it.
        let truth = FloodFrequency {
            loc: 30.0,
            scale: 10.0,
            shape: -0.2,
        };
        let n = 2000;
        let sample: Vec<f64> = (0..n)
            .map(|i| truth.quantile(1.0 / (1.0 - (i as f64 + 0.5) / n as f64)))
            .collect();
        let (_, _, t3) = l_moments(&sample).unwrap();
        let k = gev_shape_from_t3(t3);
        assert!((k - truth.shape).abs() < 0.02, "{k}");
        let fit = FloodFrequency::fit_l_moments(&sample, k).unwrap();
        assert!((fit.quantile(100.0) - truth.quantile(100.0)).abs() / truth.quantile(100.0) < 0.03);
        assert!((fit.mean() - sample.iter().sum::<f64>() / n as f64).abs() < 1e-6 * fit.mean());
    }

    #[test]
    fn a_heavy_tail_gives_shorter_return_periods_than_gumbel() {
        let sample = [0.3, 0.5, 0.8, 1.0, 1.2, 1.5, 2.0, 3.0, 6.0, 8.5];
        let gumbel = FloodFrequency::fit_l_moments(&sample, 0.0).unwrap();
        let heavy = FloodFrequency::fit_l_moments(&sample, -0.3).unwrap();
        assert!(heavy.return_period(24.0) < gumbel.return_period(24.0));
    }
}

/// Flood exposure of one unit in the season, filled by the adapter.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FloodSite {
    pub unit: usize,
    /// Highest daily flow of the season at the unit's reach, after reservoirs (and, later,
    /// retention areas), m3/s.
    pub peak_m3s: f64,
    /// Annual maximum daily flow of the reach from the long-run record.
    pub annual_max: FloodFrequency,
    /// Flow up to which the settlements of the unit are protected, m3/s.
    pub protection_m3s: f64,
    /// People of the unit, at country scale (`mandatory::flood_scale`).
    pub people: f64,
    /// Return period the settlements are protected against without projects, and the design
    /// return period of the flood-protection projects, years (the flood maps use them; the
    /// power law of a package without maps uses `protection_m3s`).
    #[serde(default)]
    pub base_years: f64,
    #[serde(default)]
    pub design_years: f64,
    /// Condition-weighted share (0..1) of the flood-zone people that flood-protection projects
    /// cover.
    #[serde(default)]
    pub cover: f64,
    /// Factor from the catchment to the country of a flood (`mandatory::flood_scale`).
    #[serde(default)]
    pub scale: f64,
    /// The unprotected footprint of the flood maps at the return period of the peak
    /// (`flood_maps.rs`); `None` in a package without flood maps.
    #[serde(default)]
    pub mapped: Option<MappedFlood>,
}

/// The footprint of a peak on the flood maps of its unit, without protection (catchment scale).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MappedFlood {
    /// Inundated area, km2.
    pub area_km2: f64,
    /// Mean water depth over it, m.
    pub depth_m: f64,
    /// Share of the unit's people living on it (0..1).
    pub people_share: f64,
    /// Direct damage at the asset stock of the reference year, million EUR at 2020 prices.
    pub assets_meur: f64,
}

/// What the recurring costs of the water fund depend on besides the water balance, filled by
/// the adapter (`mandatory.rs`). Persons at country scale.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CostDrivers {
    /// Persons connected to the public water supply and to public sewers.
    pub supply_connected: f64,
    pub sewer_connected: f64,
    /// Capacity that the municipal waterworks added this season (wells, springs, river intakes
    /// of the player's units, growing with the demand) and the sum added since the start, m3/day
    /// at country scale. The stock of the start year is not counted: the network running cost
    /// is calibrated to it.
    pub works_added_m3d: f64,
    pub works_grown_m3d: f64,
    /// Treatment of the public water from rivers and reservoirs in the season, USD.
    #[serde(default)]
    pub surface_treatment_usd: f64,
    /// Stations of the monitoring network: type id, number at country scale.
    pub stations: Vec<(String, f64)>,
    /// Owned knowledge nodes: id and tier.
    pub research_nodes: Vec<(String, u32)>,
    /// Diarrhoea cases (cholera excluded) of the people whose tap water failed the microbial
    /// check: the cases of every node times its share of failing days.
    pub waterborne_cases: f64,
    /// Flood exposure of every unit.
    pub floods: Vec<FloodSite>,
    /// Damage of the season's river ice jams, debris flows and avalanches to the supply works,
    /// drawn by the adapter (`docs/modules/hazards.md`).
    pub hazards: Vec<HazardDamage>,
}

/// One hazard that damaged the supply works of a unit.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HazardDamage {
    /// `ice_jam`, `debris_flow` or `avalanche`.
    pub kind: String,
    pub unit: usize,
    /// Repair paid by the water fund, million EUR.
    pub repair_meur: f64,
}

/// Water of a unit in the season by sector, m3.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitWater {
    pub unit: usize,
    pub requested_m3: PerSector,
    pub delivered_m3: PerSector,
}

/// Own water of the industry and the power stations of a unit in the season (in this order), m3: not in the
/// sector figures of the summary, which hold the water of the towns and farms and what they pay for.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorksWater {
    pub unit: usize,
    pub requested_m3: [f64; 2],
    pub delivered_m3: [f64; 2],
}

/// Unserved share of a volume, 0 without demand.
pub fn unserved_share(requested_m3: f64, delivered_m3: f64) -> f64 {
    if requested_m3 > 0.0 {
        (1.0 - delivered_m3 / requested_m3).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Share that lacks at least one of two supplies which run short independently.
pub fn either(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        return a;
    }
    1.0 - (1.0 - a) * (1.0 - b)
}

/// Summary of one simulated season.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeasonSummary {
    pub population: f64,
    /// Share of the population served by the public network, 0 to 1.
    pub served_share: f64,
    pub requested_m3: PerSector,
    pub delivered_m3: PerSector,
    /// Household demand and delivery in rural nodes.
    pub rural_requested_m3: f64,
    pub rural_delivered_m3: f64,
    pub reasons: Vec<ReasonVolume>,
    pub capital: CapitalSupply,
    pub health: HealthSummary,
    /// Share of river reach-days at or above the environmental flow, 0 to 1 (1 = ecology fine).
    pub ecology_index: f64,
    /// Greenhouse-gas emissions relative to the campaign start (1 = start).
    pub emissions_index: f64,
    pub borders: Vec<BorderObs>,
    /// Drivers of the recurring costs (connections, stations, research, floods).
    pub costs: CostDrivers,
    /// Hydropower of the season for the energy system (`energy.rs`).
    pub energy: crate::energy::EnergySummary,
    /// The finished harvest year for the food system (`food.rs`), once a year.
    pub food: crate::food::FoodSummary,
    /// Water asked and delivered by unit, only for a game that runs the economic model (`economy2`); empty, and absent from
    /// the save, without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unit_supply: Vec<UnitWater>,
    /// Works with their own water by unit; empty without them.
    #[serde(default)]
    pub works: Vec<WorksWater>,
    /// Share of the season's capacity that large outages close by cell of the economic model (`state * products +
    /// product`, `outage::EconomyOutage::closed_cells`); empty, and absent from the save, without an outage or the model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub power_closed: Vec<f64>,
    /// Share of the electricity demand served in an outage by state and week (`state * 13 + week`, `outage::EconomyOutage::weekly`):
    /// tells the economic model in which weeks the capacity of `power_closed` is lost; empty: spread over the season.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub power_served: Vec<f64>,
    /// What may close transport links in the season, with days from its start (`economy2::transport`); empty, and absent from the save,
    /// without the links.
    #[serde(default, skip_serializing_if = "Triggers::is_empty")]
    pub transport: Triggers,
    /// Warming of the extremes on the lines against the years of the record of railway faults, K; only for a game with passenger travel
    /// (`economy2::passengers`), absent from the save without it.
    #[serde(default, skip_serializing_if = "no_warming")]
    pub line_warming_k: f64,
}

fn no_warming(k: &f64) -> bool {
    *k == 0.0
}

/// Largest volume that counts as a rounding residue where `total_m3` is requested in all, m3: a part in 10^12 of it (sums of
/// daily volumes are exact to about 10^-13), at least a millilitre. The daily sums of the irrigation demand can leave 10^-13 m3
/// in a season without irrigation; undelivered, that would be a complete shortage of the sector.
pub fn rounding_m3(total_m3: f64) -> f64 {
    (1e-12 * total_m3).max(1e-6)
}

impl SeasonSummary {
    /// A calm season: everything delivered, no disease, no border data.
    pub fn calm(population: f64) -> SeasonSummary {
        SeasonSummary {
            population,
            served_share: 1.0,
            requested_m3: [1.0e8; 5],
            delivered_m3: [1.0e8; 5],
            rural_requested_m3: 1.0e7,
            rural_delivered_m3: 1.0e7,
            reasons: Vec::new(),
            capital: CapitalSupply {
                requested_m3: 1.0e7,
                delivered_m3: 1.0e7,
                reserve_m3: 1.0e9,
                water_shortage_m3: 0.0,
            },
            health: HealthSummary {
                cases: 0.0,
                deaths: 0.0,
                relative_risk: 1.0,
                safe_share: 1.0,
                ..HealthSummary::default()
            },
            ecology_index: 0.8,
            emissions_index: 1.0,
            borders: Vec::new(),
            costs: CostDrivers::default(),
            energy: crate::energy::EnergySummary::default(),
            food: crate::food::FoodSummary::default(),
            unit_supply: Vec::new(),
            works: Vec::new(),
            power_closed: Vec::new(),
            power_served: Vec::new(),
            transport: Triggers::default(),
            line_warming_k: 0.0,
        }
    }

    /// Water billed through the public network: delivered household and industry water, m3.
    pub fn billed_m3(&self) -> f64 {
        self.delivered_m3[Sector::Household as usize] + self.delivered_m3[Sector::Industry as usize]
    }

    /// Demand up to this volume is no demand but what rounding leaves ([`rounding_m3`]), m3.
    pub fn rounding_m3(&self) -> f64 {
        rounding_m3(self.requested_m3.iter().sum())
    }

    /// Unserved share of a sector, 0 to 1 (0 when nothing was requested).
    pub fn shortage_frac(&self, s: Sector) -> f64 {
        let r = self.requested_m3[s as usize];
        if r <= self.rounding_m3() {
            0.0
        } else {
            (1.0 - self.delivered_m3[s as usize] / r).clamp(0.0, 1.0)
        }
    }

    /// Unserved share of a sector with its own works: a producer stands still without the water of the town or
    /// without its own.
    pub fn producer_shortage(&self, sectors: &[Sector]) -> f64 {
        let (mut asked, mut got) = (0.0, 0.0);
        for w in &self.works {
            for (k, s) in [Sector::Industry, Sector::Energy].iter().enumerate() {
                if sectors.contains(s) {
                    asked += w.requested_m3[k];
                    got += w.delivered_m3[k];
                }
            }
        }
        either(self.shortage_frac_of(sectors), unserved_share(asked, got))
    }

    /// Unserved share of rural household demand; falls back to the household sector.
    pub fn rural_shortage_frac(&self) -> f64 {
        if self.rural_requested_m3 <= self.rounding_m3() {
            self.shortage_frac(Sector::Household)
        } else {
            (1.0 - self.rural_delivered_m3 / self.rural_requested_m3).clamp(0.0, 1.0)
        }
    }

    /// Share of the capital's demand unserved because the water was not there.
    pub fn capital_water_shortage_frac(&self) -> f64 {
        if self.capital.requested_m3 <= 0.0 {
            0.0
        } else {
            (self.capital.water_shortage_m3 / self.capital.requested_m3).clamp(0.0, 1.0)
        }
    }

    /// Unserved share of the capital's demand.
    pub fn capital_shortage_frac(&self) -> f64 {
        if self.capital.requested_m3 <= 0.0 {
            0.0
        } else {
            (1.0 - self.capital.delivered_m3 / self.capital.requested_m3).clamp(0.0, 1.0)
        }
    }

    /// Unserved share over a set of sectors, weighted by their demand.
    pub fn shortage_frac_of(&self, sectors: &[Sector]) -> f64 {
        let r: f64 = sectors.iter().map(|s| self.requested_m3[*s as usize]).sum();
        if r <= self.rounding_m3() {
            return 0.0;
        }
        let d: f64 = sectors.iter().map(|s| self.delivered_m3[*s as usize]).sum();
        (1.0 - d / r).clamp(0.0, 1.0)
    }

    /// Main reasons of a sector's shortage as (kind, share of the sector's shortage), largest first.
    pub fn top_reasons(&self, s: Sector) -> Vec<(ReasonKind, f64)> {
        let total: f64 = self
            .reasons
            .iter()
            .filter(|r| r.sector == s)
            .map(|r| r.shortage_m3)
            .sum();
        let mut v: Vec<(ReasonKind, f64)> = Vec::new();
        for r in self.reasons.iter().filter(|r| r.sector == s) {
            match v.iter_mut().find(|(k, _)| *k == r.kind) {
                Some(e) => e.1 += r.shortage_m3,
                None => v.push((r.kind, r.shortage_m3)),
            }
        }
        if total > 0.0 {
            for e in &mut v {
                e.1 /= total;
            }
        }
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }
}

/// Role of each demand node of the simulation, set by the adapter from region data.
#[derive(Clone, Debug, Default)]
pub struct NodeRoles {
    /// Node indices of the capital city.
    pub capital: Vec<usize>,
    /// Node indices of rural settlements.
    pub rural: Vec<usize>,
}

/// Accumulates daily allocations and health outcomes into a [`SeasonSummary`].
#[derive(Clone, Debug, Default)]
pub struct SummaryBuilder {
    requested: PerSector,
    delivered: PerSector,
    rural_req: f64,
    rural_del: f64,
    cap_req: f64,
    cap_del: f64,
    cap_water_short: f64,
    reasons: Vec<ReasonVolume>,
    cases: f64,
    deaths: f64,
    rr_people: f64,
    people: f64,
    safe_people: f64,
    cholera_cases: f64,
    cholera_deaths: f64,
    /// Water by unit, only after [`SummaryBuilder::keep_units`].
    units: Option<Vec<Option<(PerSector, PerSector)>>>,
}

impl SummaryBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Also collects the water asked and delivered by unit (`SeasonSummary::unit_supply`).
    pub fn keep_units(&mut self) {
        self.units.get_or_insert_default();
    }

    /// Add one allocation (a day, or `days` identical days).
    pub fn add_allocation(&mut self, a: &Allocation, roles: &NodeRoles, days: f64) {
        self.add_claims(&a.claims, roles, days);
    }

    /// [`SummaryBuilder::add_allocation`] with some of the claims of an allocation.
    pub fn add_claims<'a>(
        &mut self,
        claims: impl IntoIterator<Item = &'a ClaimResult>,
        roles: &NodeRoles,
        days: f64,
    ) {
        for c in claims {
            let req = c.requested_m3d * days;
            let del = c.delivered_m3d * days;
            self.requested[c.sector as usize] += req;
            self.delivered[c.sector as usize] += del;
            if let Some(units) = self.units.as_mut() {
                if units.len() <= c.node {
                    units.resize_with(c.node + 1, || None);
                }
                let u = units[c.node].get_or_insert_default();
                u.0[c.sector as usize] += req;
                u.1[c.sector as usize] += del;
            }
            if c.sector == Sector::Household {
                if roles.rural.contains(&c.node) {
                    self.rural_req += req;
                    self.rural_del += del;
                }
                if roles.capital.contains(&c.node) {
                    self.cap_req += req;
                    self.cap_del += del;
                    if !c.reasons.is_empty() {
                        let water = c
                            .reasons
                            .iter()
                            .filter(|r| ReasonKind::of(r).is_water())
                            .count();
                        self.cap_water_short +=
                            c.shortage_m3d * days * water as f64 / c.reasons.len() as f64;
                    }
                }
            }
            let short = c.shortage_m3d * days;
            if short > 0.0 && !c.reasons.is_empty() {
                let part = short / c.reasons.len() as f64;
                for r in &c.reasons {
                    let kind = ReasonKind::of(r);
                    match self
                        .reasons
                        .iter_mut()
                        .find(|x| x.sector == c.sector && x.kind == kind)
                    {
                        Some(x) => x.shortage_m3 += part,
                        None => self.reasons.push(ReasonVolume {
                            sector: c.sector,
                            kind,
                            shortage_m3: part,
                        }),
                    }
                }
            }
        }
    }

    /// Add the health outcome of a group of `people` of which `safe_people` have safe water.
    pub fn add_health(&mut self, o: &Outcome, people: f64, safe_people: f64) {
        self.cases += o.cases;
        self.deaths += o.deaths;
        self.rr_people += o.relative_risk * people;
        self.people += people;
        self.safe_people += safe_people;
    }

    /// Add the cholera part of the cases and deaths (already included in the diarrhoea outcome).
    pub fn add_cholera(&mut self, cases: f64, deaths: f64) {
        self.cholera_cases += cases;
        self.cholera_deaths += deaths;
    }

    /// Build the summary; the fields the builder does not know come from the arguments.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        self,
        served_share: f64,
        capital_reserve_m3: f64,
        ecology_index: f64,
        emissions_index: f64,
        borders: Vec<BorderObs>,
    ) -> SeasonSummary {
        let people = self.people.max(1.0);
        SeasonSummary {
            population: self.people,
            served_share,
            requested_m3: self.requested,
            delivered_m3: self.delivered,
            rural_requested_m3: self.rural_req,
            rural_delivered_m3: self.rural_del,
            reasons: self.reasons,
            capital: CapitalSupply {
                requested_m3: self.cap_req,
                delivered_m3: self.cap_del,
                reserve_m3: capital_reserve_m3,
                water_shortage_m3: self.cap_water_short,
            },
            health: HealthSummary {
                cases: self.cases,
                deaths: self.deaths,
                relative_risk: if self.people > 0.0 {
                    self.rr_people / people
                } else {
                    1.0
                },
                safe_share: (self.safe_people / people).clamp(0.0, 1.0),
                cholera_cases: self.cholera_cases,
                cholera_deaths: self.cholera_deaths,
                surveillance: false,
            },
            ecology_index,
            emissions_index,
            borders,
            costs: CostDrivers::default(),
            energy: crate::energy::EnergySummary::default(),
            food: crate::food::FoodSummary::default(),
            power_closed: Vec::new(),
            power_served: Vec::new(),
            transport: Triggers::default(),
            line_warming_k: 0.0,
            works: Vec::new(),
            unit_supply: self
                .units
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .filter_map(|(unit, water)| Some((unit, water?)))
                .map(|(unit, (requested_m3, delivered_m3))| UnitWater {
                    unit,
                    requested_m3,
                    delivered_m3,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A producer needs the water of the town and its own; without works nothing changes.
    #[test]
    fn a_producer_stands_still_without_its_own_water() {
        let mut s = SeasonSummary::calm(1.0e6);
        let before = s.producer_shortage(&[Sector::Industry]);
        assert_eq!(before, s.shortage_frac_of(&[Sector::Industry]));
        s.works = vec![WorksWater {
            unit: 0,
            requested_m3: [100.0, 0.0],
            delivered_m3: [75.0, 0.0],
        }];
        let own = s.producer_shortage(&[Sector::Industry]);
        assert!((own - (1.0 - 0.75 * (1.0 - before))).abs() < 1e-12);
        assert_eq!(
            s.producer_shortage(&[Sector::Energy]),
            s.shortage_frac_of(&[Sector::Energy])
        );
    }

    fn claim(
        node: usize,
        sector: Sector,
        req: f64,
        del: f64,
        reasons: Vec<ShortageReason>,
    ) -> ClaimResult {
        ClaimResult {
            node,
            sector,
            requested_m3d: req,
            delivered_m3d: del,
            shortage_m3d: req - del,
            withdrawals: Default::default(),
            reasons,
        }
    }

    fn alloc(claims: Vec<ClaimResult>) -> Allocation {
        Allocation {
            claims,
            source_withdrawal_m3d: vec![],
            source_kind: vec![],
            return_flows: vec![],
            consumed_m3d: 0.0,
            lost_m3d: 0.0,
        }
    }

    #[test]
    fn builder_aggregates_sectors_roles_and_reasons() {
        let a = alloc(vec![
            claim(
                0,
                Sector::Household,
                100.0,
                60.0,
                vec![
                    ShortageReason::SourceDry { source: 0 },
                    ShortageReason::EnvironmentalFlow { source: 0 },
                ],
            ),
            claim(1, Sector::Household, 50.0, 50.0, vec![]),
            claim(
                1,
                Sector::Agriculture,
                200.0,
                100.0,
                vec![ShortageReason::OutrankedAtSource { source: 1 }],
            ),
        ]);
        let roles = NodeRoles {
            capital: vec![1],
            rural: vec![0],
        };
        let mut b = SummaryBuilder::new();
        b.add_allocation(&a, &roles, 10.0);
        b.add_health(
            &Outcome {
                cases: 5.0,
                deaths: 1.0,
                relative_risk: 2.0,
            },
            1000.0,
            900.0,
        );
        let s = b.finish(0.9, 5.0e6, 0.7, 1.0, vec![]);
        assert!((s.shortage_frac(Sector::Household) - 40.0 / 150.0).abs() < 1e-12);
        assert!((s.shortage_frac(Sector::Agriculture) - 0.5).abs() < 1e-12);
        assert!((s.rural_shortage_frac() - 0.4).abs() < 1e-12);
        assert_eq!(s.capital_shortage_frac(), 0.0);
        let top = s.top_reasons(Sector::Household);
        assert_eq!(top.len(), 2);
        assert!((top[0].1 - 0.5).abs() < 1e-12);
        assert_eq!(s.health.relative_risk, 2.0);
        assert!((s.health.safe_share - 0.9).abs() < 1e-12);
        // Reasons add up to the shortage.
        let tot: f64 = s.reasons.iter().map(|r| r.shortage_m3).sum();
        assert!((tot - (400.0 + 1000.0)).abs() < 1e-9);
    }

    /// Autumn 2087 of a campaign on Austria: 1.6e-13 m3 of irrigation demand were left of rounding, and none was delivered.
    #[test]
    fn a_rounding_residue_is_no_shortage() {
        use Sector::{Agriculture, Household, Livestock};
        let mut s = SeasonSummary::calm(1.0e6);
        s.requested_m3 = [0.0; 5];
        s.requested_m3[Household as usize] = 2.0e8;
        s.delivered_m3 = s.requested_m3;
        s.requested_m3[Agriculture as usize] = 1.6e-13;
        s.rural_requested_m3 = 1.6e-13;
        s.rural_delivered_m3 = 0.0;
        assert_eq!(s.shortage_frac(Agriculture), 0.0);
        assert_eq!(s.shortage_frac_of(&[Agriculture, Livestock]), 0.0);
        assert_eq!(s.rural_shortage_frac(), 0.0);
        // Also without any other demand.
        s.requested_m3[Household as usize] = 0.0;
        assert_eq!(s.shortage_frac(Agriculture), 0.0);
        // A small demand that stays dry is a shortage, a cubic metre in a country too.
        s.requested_m3[Household as usize] = 2.0e8;
        s.requested_m3[Agriculture as usize] = 1.0;
        assert_eq!(s.shortage_frac(Agriculture), 1.0);
    }
}
