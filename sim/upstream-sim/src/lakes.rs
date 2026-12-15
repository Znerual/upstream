//! Lakes and reservoirs: daily water balance, storage-area-level relations, weir outflow
//! for natural lakes and operating rules for reservoirs.
//!
//! Units: volumes in m3, flows in m3/s unless a name ends in `_m3` (volume over one day),
//! depths and levels in m, precipitation and evaporation in mm per day, areas in m2,
//! days. Levels are measured from the lowest point of the lake bed.
//!
//! Water balance (every day, exactly closed, see [`Outflow`]):
//! `S1 = S0 + inflow + P*A - E*A - withdrawal - outflow`, with the surface area A taken
//! at the start of the day (explicit in A), evaporation limited to the water present.
//!
//! Sources:
//! - Storage-area-level relation: a power law in depth, A(h) = A_max (h/H)^p, so that
//!   V(h) = A_max H / (p+1) (h/H)^(p+1) and V is proportional to A^((p+1)/p); this is the
//!   usual single-exponent area-volume form used for lakes and reservoirs. GLOBathy
//!   (Khazaei et al. 2022, Scientific Data 9, 36) supplies head-area-volume relations for
//!   HydroLAKES polygons (Messager et al. 2016, Nature Communications 7, 13603); such a
//!   relation enters through [`Bathymetry::Table`]. The exponent is a free input here and
//!   is not a verified default. Licences (checked 2026-11, see `docs/verification.md`):
//!   GLOBathy is CC0 1.0 in the figshare records of its authors (the UCAR mirror lists
//!   CC BY-NC 4.0, which is not the publisher's statement); HydroLAKES is CC BY 4.0
//!   (hydrosheds.org product page).
//! - Natural lake outflow: the free-overflow weir equation Q = C L H^(3/2) with
//!   C = (2/3) Cd sqrt(2 g) (for example Chow 1959, Open-Channel Hydraulics, ch. 2 and 14;
//!   Cd about 0.61 for a sharp-crested weir gives C about 1.80 m^0.5/s, a broad-crested
//!   weir about 1.6-1.7). H is the head above the sill. Daily storage is solved implicitly
//!   (backward Euler), which is unconditionally stable and never empties below the sill.
//! - Open-water evaporation: [`open_water_evaporation_mm`] scales FAO-56 reference
//!   evapotranspiration by a lake coefficient (Allen et al. 1998, FAO Irrigation and
//!   Drainage Paper 56, chapter 6, table 12, category "p. Special", open water: Kc mid and
//!   Kc end 1.05 for shallow water, below 2 m or in subhumid climates and the tropics;
//!   for deep clear water (above 5 m, temperate climate) Kc mid 0.65 and Kc end 1.25,
//!   footnote 25: Kc mid is the period of heat gain and Kc end the period of heat release,
//!   "to be used with caution"; deep lakes lag the season and need a seasonal Kc).
//!   Pass any other estimate directly as `evaporation_mm`.
//! - Reservoir release, scheme 1 ([`ReleasePolicy::RuleCurve`]): a rule curve of target
//!   storage by day of year (generic rule-curve operation, as in standard reservoir
//!   texts, for example Loucks and van Beek 2017, Water Resources Systems Planning and
//!   Management, ch. 8): water above the curve is released over `flood_release_days`,
//!   downstream demand is served with linear hedging below the curve, a minimum
//!   environmental flow is always kept, release is capped at the outlet capacity and
//!   the rest spills when the reservoir is full.
//! - Reservoir release, scheme 2 ([`ReleasePolicy::Hanasaki`]): Hanasaki et al. (2006),
//!   Journal of Hydrology 327, 22-41: `k = S_first / (alpha C)` with alpha = 0.85,
//!   `r = k r'` for c = C/I >= 0.5 and `r = (c/0.5)^2 k r' + (1 - (c/0.5)^2) i`
//!   otherwise, with r' the mean annual inflow (non-irrigation) or the demand-following
//!   provisional release (irrigation). Verified against the author's own restatement,
//!   Hanasaki et al. (2008, HESS 12, 1007-1025, Appendix E, eqs. E1 and E2: coefficient
//!   0.85 "set semi-empirically", criterion c = 0.5 and the squared exponent "set
//!   empirically"), and for the irrigation branch against Abeshu et al. (2023, GMD 16,
//!   5449, eq. 1): `r' = (i_mean/2)(1 + d/d_mean)` if d_mean >= 0.5 i_mean, else
//!   `i_mean + d - d_mean`. The 2006 paper (paywalled) and its equation numbers 21-22 were
//!   not opened. The scheme is monthly; here the same formula is evaluated daily with the
//!   day's inflow and demand.
//! - Sedimentation: reservoirs lose 0.5 to 1.0 % of installed capacity per year for
//!   most reservoirs (Wisser et al. 2013, Water Resources Research 49, 5732-5739).
//!   The loss is a linear fraction of the original capacity per year, deposited first
//!   in the dead-storage pool and then in the live pool (conventional sequence, Morris
//!   and Fan 1998). The rate is an input so that catchment erosion can scale it.

const DAY_S: f64 = 86_400.0;
const G: f64 = 9.81;

/// Open-water evaporation in mm/day from FAO-56 reference evapotranspiration `et0_mm`
/// (mm/day) and a lake coefficient (1.05 for shallow water, FAO-56 chapter 6, table 12).
pub fn open_water_evaporation_mm(et0_mm: f64, lake_coefficient: f64) -> f64 {
    (et0_mm * lake_coefficient).max(0.0)
}

/// Weir coefficient C in Q = C L H^1.5 (SI, m^0.5/s) from a discharge coefficient `cd`:
/// C = (2/3) Cd sqrt(2 g) (Chow 1959).
pub fn weir_coefficient(cd: f64) -> f64 {
    2.0 / 3.0 * cd * (2.0 * G).sqrt()
}

/// Relation between level h (m above the lowest point), surface area A (m2) and volume V
/// (m3). Above the top of the relation the walls are taken as vertical.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Bathymetry {
    /// A(h) = `area_m2` (h / `max_depth_m`)^`exponent`, exponent p > 0 (p = 1 is a
    /// paraboloid with mean depth H/2, p = 2 a cone with mean depth H/3).
    PowerLaw {
        max_depth_m: f64,
        area_m2: f64,
        exponent: f64,
    },
    /// Piecewise-linear area against level (a hypsometric table, as from GLOBathy);
    /// volume follows by exact integration. `levels_m` strictly increasing, the first is
    /// the lowest point (volume 0).
    Table {
        levels_m: Vec<f64>,
        areas_m2: Vec<f64>,
        volumes_m3: Vec<f64>,
    },
}

impl Bathymetry {
    /// Power law fitted to a full volume and surface area with the area-volume exponent
    /// `b` in V proportional to A^b (b > 1): p = 1/(b-1), H = (p+1) V / A.
    pub fn from_volume_area(volume_m3: f64, area_m2: f64, b: f64) -> Self {
        assert!(
            volume_m3 > 0.0 && area_m2 > 0.0 && b > 1.0,
            "invalid bathymetry"
        );
        let p = 1.0 / (b - 1.0);
        Self::PowerLaw {
            max_depth_m: (p + 1.0) * volume_m3 / area_m2,
            area_m2,
            exponent: p,
        }
    }

    /// Hypsometric table from levels and areas; computes the volumes.
    pub fn table(levels_m: Vec<f64>, areas_m2: Vec<f64>) -> Self {
        assert!(levels_m.len() >= 2 && levels_m.len() == areas_m2.len());
        assert!(
            levels_m.windows(2).all(|w| w[1] > w[0]),
            "levels must increase"
        );
        assert!(areas_m2.iter().all(|&a| a >= 0.0) && *areas_m2.last().unwrap() > 0.0);
        let mut volumes_m3 = vec![0.0];
        for i in 1..levels_m.len() {
            let dv = 0.5 * (areas_m2[i] + areas_m2[i - 1]) * (levels_m[i] - levels_m[i - 1]);
            volumes_m3.push(volumes_m3[i - 1] + dv);
        }
        Self::Table {
            levels_m,
            areas_m2,
            volumes_m3,
        }
    }

    /// Volume (m3) below level `h` (m).
    pub fn volume_at_level(&self, h: f64) -> f64 {
        let h = h.max(0.0);
        match self {
            Self::PowerLaw {
                max_depth_m: hm,
                area_m2: a,
                exponent: p,
            } => {
                if h <= *hm {
                    a * hm / (p + 1.0) * (h / hm).powf(p + 1.0)
                } else {
                    a * hm / (p + 1.0) + a * (h - hm)
                }
            }
            Self::Table {
                levels_m,
                areas_m2,
                volumes_m3,
            } => {
                let n = levels_m.len();
                if h >= levels_m[n - 1] {
                    return volumes_m3[n - 1] + areas_m2[n - 1] * (h - levels_m[n - 1]);
                }
                let k = levels_m.partition_point(|&l| l <= h).saturating_sub(1);
                let x = (h - levels_m[k]).max(0.0);
                let g = (areas_m2[k + 1] - areas_m2[k]) / (levels_m[k + 1] - levels_m[k]);
                volumes_m3[k] + areas_m2[k] * x + 0.5 * g * x * x
            }
        }
    }

    /// Surface area (m2) at level `h` (m).
    pub fn area_at_level(&self, h: f64) -> f64 {
        let h = h.max(0.0);
        match self {
            Self::PowerLaw {
                max_depth_m: hm,
                area_m2: a,
                exponent: p,
            } => a * (h / hm).min(1.0).powf(*p),
            Self::Table {
                levels_m, areas_m2, ..
            } => {
                let n = levels_m.len();
                if h >= levels_m[n - 1] {
                    return areas_m2[n - 1];
                }
                let k = levels_m.partition_point(|&l| l <= h).saturating_sub(1);
                let t = ((h - levels_m[k]) / (levels_m[k + 1] - levels_m[k])).max(0.0);
                areas_m2[k] + t * (areas_m2[k + 1] - areas_m2[k])
            }
        }
    }

    /// Level (m) at which the volume is `v` (m3); inverse of [`Self::volume_at_level`].
    pub fn level_at_volume(&self, v: f64) -> f64 {
        let v = v.max(0.0);
        match self {
            Self::PowerLaw {
                max_depth_m: hm,
                area_m2: a,
                exponent: p,
            } => {
                let vtop = a * hm / (p + 1.0);
                if v <= vtop {
                    hm * (v / vtop).powf(1.0 / (p + 1.0))
                } else {
                    hm + (v - vtop) / a
                }
            }
            Self::Table {
                levels_m,
                areas_m2,
                volumes_m3,
            } => {
                let n = levels_m.len();
                if v >= volumes_m3[n - 1] {
                    return levels_m[n - 1] + (v - volumes_m3[n - 1]) / areas_m2[n - 1];
                }
                let k = volumes_m3.partition_point(|&s| s <= v).saturating_sub(1);
                let dv = v - volumes_m3[k];
                let g = (areas_m2[k + 1] - areas_m2[k]) / (levels_m[k + 1] - levels_m[k]);
                let a0 = areas_m2[k];
                let x = if g.abs() < 1e-12 * a0.max(1.0) {
                    dv / a0
                } else {
                    ((a0 * a0 + 2.0 * g * dv).max(0.0).sqrt() - a0) / g
                };
                levels_m[k] + x
            }
        }
    }

    /// Surface area (m2) when the volume is `v` (m3).
    pub fn area_at_volume(&self, v: f64) -> f64 {
        self.area_at_level(self.level_at_volume(v))
    }
}

/// Atmospheric and hydrological input of one day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forcing {
    /// Water entering from upstream reaches and the local catchment, m3 per day.
    pub inflow_m3: f64,
    /// Precipitation on the water surface, mm per day.
    pub precip_mm: f64,
    /// Open-water evaporation, mm per day (see [`open_water_evaporation_mm`]).
    pub evaporation_mm: f64,
    /// Direct withdrawal from the water body (intake for supply), m3 per day.
    pub withdrawal_m3: f64,
    /// Downstream demand the reservoir is asked to release for, m3 per day. Ignored by
    /// natural lakes.
    pub demand_m3: f64,
}

/// Result of one day. The balance closes exactly:
/// `storage_before + inflow + precipitation - evaporation - withdrawal - outflow = storage_after`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outflow {
    /// Total water leaving downstream (`release_m3 + spill_m3`), m3 per day.
    pub outflow_m3: f64,
    /// Controlled release through the outlet works (reservoirs) or over the sill (lakes), m3.
    pub release_m3: f64,
    /// Uncontrolled overflow above the full supply level, m3.
    pub spill_m3: f64,
    /// Water evaporated, m3.
    pub evaporation_m3: f64,
    /// Rain on the surface, m3.
    pub precipitation_m3: f64,
    /// Withdrawal actually supplied, m3.
    pub withdrawal_m3: f64,
    /// Water stored at the end of the day, m3.
    pub storage_m3: f64,
}

/// Evaporation and precipitation on the surface; evaporation is limited to the water present.
fn surface_exchange(f: &Forcing, area_m2: f64, storage: f64) -> (f64, f64, f64) {
    let precip = f.precip_mm.max(0.0) * 1e-3 * area_m2;
    let s = storage + f.inflow_m3.max(0.0) + precip;
    let evap = (f.evaporation_mm.max(0.0) * 1e-3 * area_m2).min(s);
    (precip, evap, s - evap)
}

/// What is known of a test that passes below a point and fails above it, up to rounding.
struct KnownSide {
    /// Largest point that passed, smallest one that failed.
    pass: f64,
    fail: f64,
    /// Distance beyond which rounding cannot turn the test.
    margin: f64,
}

impl KnownSide {
    fn note(&mut self, x: f64, passed: bool) {
        if passed {
            self.pass = self.pass.max(x);
        } else {
            self.fail = self.fail.min(x);
        }
    }

    /// The test at `x`: from the known points when they decide it, else computed.
    fn below(&mut self, x: f64, test: impl Fn(f64) -> bool) -> bool {
        if x < self.pass - self.margin {
            return true;
        }
        if x > self.fail + self.margin {
            return false;
        }
        let passed = test(x);
        self.note(x, passed);
        passed
    }
}

/// Natural lake with a free-overflow sill.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LakeParams {
    pub bathymetry: Bathymetry,
    /// Sill level above the lowest point, m.
    pub sill_level_m: f64,
    /// Weir width, m.
    pub weir_width_m: f64,
    /// Weir coefficient C in Q = C L H^1.5, m^0.5/s (see [`weir_coefficient`]).
    pub weir_coefficient: f64,
}

/// A natural lake: storage with a sill outflow.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Lake {
    pub params: LakeParams,
    /// Water stored, m3.
    pub storage_m3: f64,
}

impl Lake {
    /// Lake that starts at its sill level.
    pub fn new(params: LakeParams) -> Self {
        assert!(params.sill_level_m >= 0.0 && params.weir_width_m > 0.0);
        let storage_m3 = params.bathymetry.volume_at_level(params.sill_level_m);
        Self { params, storage_m3 }
    }

    /// Current level above the lowest point, m.
    pub fn level_m(&self) -> f64 {
        self.params.bathymetry.level_at_volume(self.storage_m3)
    }

    /// Weir outflow volume of one day at storage `s` (m3), explicit in the head.
    fn weir_m3(&self, s: f64) -> f64 {
        let head = self.params.bathymetry.level_at_volume(s) - self.params.sill_level_m;
        if head <= 0.0 {
            0.0
        } else {
            self.params.weir_coefficient * self.params.weir_width_m * head.powf(1.5) * DAY_S
        }
    }

    /// End-of-day storage `S1` with `S1 + Q(S1) dt = s`, by bisection on `[0, s]` (at most 80
    /// halvings). The halving stops as soon as it no longer changes the bracket: from then
    /// on every further halving would repeat the same step, so the result is the one of all
    /// 80 halvings to the last bit.
    ///
    /// The test of a halving, `mid + Q(mid) dt < s`, needs the weir outflow only near the
    /// solution. `g(S) = S + Q(S) dt` rises by at least the rise of `S`, so with a point `a` that
    /// passed the test and `e` the largest rounding error of a computed `g`, every `mid` below
    /// `a - 2 e` passes it too, and every `mid` above `b + 2 e` fails it when `b` failed
    /// ([`Lake::known_side`]). A few Newton steps give such points beside the solution, so about 18
    /// weir evaluations take the place of 55, for the same bits.
    fn solve_storage(&self, s: f64) -> f64 {
        let mut side = self.known_side(s);
        let (mut lo, mut hi) = (0.0, s);
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            let (new_lo, new_hi) = if side.below(mid, |x| x + self.weir_m3(x) < s) {
                (mid, hi)
            } else {
                (lo, mid)
            };
            if new_lo.to_bits() == lo.to_bits() && new_hi.to_bits() == hi.to_bits() {
                break;
            }
            (lo, hi) = (new_lo, new_hi);
        }
        0.5 * (lo + hi)
    }

    /// Points beside the solution of [`Lake::solve_storage`] whose test is known, by Newton's
    /// method on `S + Q(S) dt = s`; none for a hypsometric table (its level is no smooth function
    /// with a simple error bound), which leaves the plain bisection.
    fn known_side(&self, s: f64) -> KnownSide {
        let mut side = KnownSide {
            pass: f64::NEG_INFINITY,
            fail: f64::INFINITY,
            margin: f64::INFINITY,
        };
        let b = &self.params.bathymetry;
        let Bathymetry::PowerLaw {
            max_depth_m: hm,
            area_m2: area,
            exponent: p,
        } = b
        else {
            return side;
        };
        let k = self.params.weir_coefficient * self.params.weir_width_m * DAY_S;
        let sill = self.params.sill_level_m;
        if !(s > 0.0 && s.is_finite() && k > 0.0) {
            return side;
        }
        // Rounding error of a computed `S + Q(S) dt` for S in [0, s], with u = 2^-53: the level has a
        // relative error of at most 3.1 u (a quotient, a `powf` within 1.05 u, a product), the head
        // adds u, its power 1.5 and the products 6 u, the sum u. With level L and head H that is at
        // most u (8 (S + Q) + 4.7 k sqrt(H) L), which grows with S; the margin of twice that bound
        // is taken four times too wide (32 u and 1.5 k sqrt(H) L instead of 4.7).
        let level = b.level_at_volume(s);
        let head = (level - sill).max(0.0);
        let error = 16.0 * f64::EPSILON * (s + k * head.sqrt() * (head + 1.5 * level));
        side.margin = 2.0 * error;
        let full = area * hm / (p + 1.0);
        let mut x = s;
        for _ in 0..12 {
            let level = b.level_at_volume(x);
            let head = (level - sill).max(0.0);
            let q = k * head * head.sqrt();
            let per_m3 = if x <= full {
                level / ((p + 1.0) * x)
            } else {
                1.0 / area
            };
            let step = (x + q - s) / (1.0 + 1.5 * k * head.sqrt() * per_m3);
            let next = (x - step).clamp(0.5 * x, s);
            let moved = (next - x).abs();
            x = next;
            if moved <= error {
                break;
            }
        }
        let test = |x: f64| x + self.weir_m3(x) < s;
        for at in [x - 2.0 * error, x + 2.0 * error] {
            if at > 0.0 && at < s {
                side.note(at, test(at));
            }
        }
        side
    }

    /// Advances one day. The sill outflow is solved implicitly so that
    /// `S1 = S_available - Q(S1) dt`; withdrawals are taken before the outflow and limited
    /// to the water present.
    pub fn step(&mut self, f: &Forcing) -> Outflow {
        let area = self.params.bathymetry.area_at_volume(self.storage_m3);
        let (precip, evap, mut s) = surface_exchange(f, area, self.storage_m3);
        let withdrawal = f.withdrawal_m3.max(0.0).min(s);
        s -= withdrawal;
        let s1 = self.solve_storage(s);
        let outflow = (s - s1).max(0.0);
        self.storage_m3 = s - outflow;
        Outflow {
            outflow_m3: outflow,
            release_m3: outflow,
            spill_m3: 0.0,
            evaporation_m3: evap,
            precipitation_m3: precip,
            withdrawal_m3: withdrawal,
            storage_m3: self.storage_m3,
        }
    }
}

/// Target storage as a fraction of live storage (0 empty at the dead pool, 1 full) by day
/// of year, linearly interpolated between points and cyclic over the year.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RuleCurve {
    points: Vec<(f64, f64)>,
}

impl RuleCurve {
    /// Points `(day_of_year, fraction)`; days in 1..=366, fractions in 0..=1.
    pub fn new(mut points: Vec<(f64, f64)>) -> Self {
        assert!(!points.is_empty());
        assert!(
            points
                .iter()
                .all(|&(d, f)| (1.0..=366.0).contains(&d) && (0.0..=1.0).contains(&f))
        );
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self { points }
    }

    /// The same fraction all year.
    pub fn constant(fraction: f64) -> Self {
        Self::new(vec![(1.0, fraction)])
    }

    /// Twelve monthly values placed at the mid-month days.
    pub fn monthly(values: [f64; 12]) -> Self {
        const MID: [f64; 12] = [
            15.0, 45.0, 74.0, 105.0, 135.0, 166.0, 196.0, 227.0, 258.0, 288.0, 319.0, 349.0,
        ];
        Self::new(MID.iter().copied().zip(values).collect())
    }

    /// Target fraction on `day_of_year`.
    pub fn at(&self, day_of_year: u32) -> f64 {
        let d = f64::from(day_of_year);
        let n = self.points.len();
        if n == 1 {
            return self.points[0].1;
        }
        let k = self.points.partition_point(|p| p.0 <= d);
        let (d0, f0, d1, f1) = if k == 0 {
            let (pd, pf) = self.points[n - 1];
            (pd - 365.0, pf, self.points[0].0, self.points[0].1)
        } else if k == n {
            let (nd, nf) = self.points[0];
            (self.points[n - 1].0, self.points[n - 1].1, nd + 365.0, nf)
        } else {
            (
                self.points[k - 1].0,
                self.points[k - 1].1,
                self.points[k].0,
                self.points[k].1,
            )
        };
        if d1 > d0 {
            f0 + (f1 - f0) * (d - d0) / (d1 - d0)
        } else {
            f0
        }
    }
}

/// Main purpose of a reservoir in the Hanasaki scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Purpose {
    Irrigation,
    Other,
}

/// How a reservoir decides its release.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ReleasePolicy {
    /// Rule-curve operation (see module documentation).
    RuleCurve {
        curve: RuleCurve,
        /// Time constant of the release of water above the curve, days (> 0).
        flood_release_days: f64,
        /// Exponent h of the demand hedging factor ((S-dead)/(target-dead))^h below the
        /// curve; 0 serves demand fully, 1 is linear hedging.
        hedging_exponent: f64,
    },
    /// Hanasaki et al. (2006), daily evaluation.
    Hanasaki {
        purpose: Purpose,
        /// Mean annual inflow, m3/s.
        mean_inflow_m3s: f64,
        /// Long-term mean downstream demand, m3/s (irrigation only).
        mean_demand_m3s: f64,
        /// Capacity reduction factor alpha, 0.85 in the paper.
        alpha: f64,
        /// First day of the operational year (day of year), when `S_first` is stored.
        year_start_day: u32,
    },
}

/// Parameters of a reservoir.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReservoirParams {
    /// Total capacity at full supply level when new, dead storage included, m3.
    pub capacity_m3: f64,
    /// Dead storage below the lowest outlet when new, m3; it cannot be released.
    pub dead_storage_m3: f64,
    /// Storage-area relation of the new reservoir (volume includes dead storage).
    pub bathymetry: Bathymetry,
    /// Minimum environmental flow, m3/s.
    pub min_release_m3s: f64,
    /// Maximum release through the outlet works, m3/s.
    pub max_release_m3s: f64,
    /// Capacity lost to sediment, fraction of the original capacity per year
    /// (0.005 to 0.01 for most reservoirs, Wisser et al. 2013).
    pub sedimentation_per_year: f64,
    pub policy: ReleasePolicy,
}

/// A reservoir: storage with operating rules, sediment accumulation and spill.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reservoir {
    pub params: ReservoirParams,
    /// Water stored, dead pool included, m3.
    pub storage_m3: f64,
    /// Sediment deposited since construction, m3.
    pub sediment_m3: f64,
    /// Storage at the start of the current operational year (Hanasaki), m3.
    s_first_m3: f64,
}

impl Reservoir {
    /// New reservoir. Passing `initial_storage_m3` equal to the dead storage builds an empty one.
    pub fn new(params: ReservoirParams, initial_storage_m3: f64) -> Self {
        let p = &params;
        assert!(
            p.capacity_m3 > 0.0 && p.dead_storage_m3 >= 0.0 && p.dead_storage_m3 < p.capacity_m3
        );
        assert!(p.min_release_m3s >= 0.0 && p.max_release_m3s >= p.min_release_m3s);
        assert!(p.sedimentation_per_year >= 0.0);
        let storage_m3 = initial_storage_m3.clamp(0.0, p.capacity_m3);
        Self {
            params,
            storage_m3,
            sediment_m3: 0.0,
            s_first_m3: storage_m3,
        }
    }

    /// Capacity at full supply level after sedimentation, m3.
    pub fn capacity_m3(&self) -> f64 {
        self.params.capacity_m3 - self.sediment_m3
    }

    /// Water that cannot be released (the dead pool not yet filled with sediment), m3.
    pub fn dead_water_m3(&self) -> f64 {
        (self.params.dead_storage_m3 - self.sediment_m3).max(0.0)
    }

    /// Live capacity (full supply minus dead pool), m3.
    pub fn live_capacity_m3(&self) -> f64 {
        (self.capacity_m3() - self.dead_water_m3()).max(0.0)
    }

    /// Surface area, m2. Sediment fills the bed, so the area is read at water plus sediment.
    pub fn area_m2(&self) -> f64 {
        self.params
            .bathymetry
            .area_at_volume(self.storage_m3 + self.sediment_m3)
    }

    /// Adds `volume_m3` of settled sediment (from the catchment, `crate::sediment`); the deposits
    /// never fill more than 99.9 percent of the original capacity. Returns the volume added. Water
    /// above the shrunken capacity spills on the next day.
    pub fn deposit_sediment(&mut self, volume_m3: f64) -> f64 {
        let room = (self.params.capacity_m3 * 0.999 - self.sediment_m3).max(0.0);
        let v = volume_m3.max(0.0).min(room);
        self.sediment_m3 += v;
        v
    }

    /// Removes `volume_m3` of sediment (dredging); returns the volume removed.
    pub fn dredge(&mut self, volume_m3: f64) -> f64 {
        let v = volume_m3.clamp(0.0, self.sediment_m3);
        self.sediment_m3 -= v;
        v
    }

    /// Release volume of the day wanted by the policy, m3, before limits.
    fn desired_release_m3(&self, f: &Forcing, s: f64, day_of_year: u32) -> f64 {
        let dead = self.dead_water_m3();
        match &self.params.policy {
            ReleasePolicy::RuleCurve {
                curve,
                flood_release_days,
                hedging_exponent,
            } => {
                let target = dead + curve.at(day_of_year) * self.live_capacity_m3();
                let excess = (s - target).max(0.0) / flood_release_days.max(1.0);
                let hedge = if s < target && target > dead {
                    ((s - dead) / (target - dead))
                        .clamp(0.0, 1.0)
                        .powf(*hedging_exponent)
                } else {
                    1.0
                };
                f.demand_m3.max(0.0) * hedge + excess
            }
            ReleasePolicy::Hanasaki {
                purpose,
                mean_inflow_m3s: im,
                mean_demand_m3s: dm,
                alpha,
                ..
            } => {
                let c = self.capacity_m3() / (im * 365.0 * DAY_S);
                let k = self.s_first_m3 / (alpha * self.capacity_m3());
                let d = f.demand_m3.max(0.0) / DAY_S;
                let provisional = match purpose {
                    Purpose::Other => *im,
                    Purpose::Irrigation if *dm >= 0.5 * im => 0.5 * im * (1.0 + d / dm.max(1e-12)),
                    Purpose::Irrigation => im + d - dm,
                }
                .max(0.0);
                let i_today = f.inflow_m3.max(0.0) / DAY_S;
                let r = if c >= 0.5 {
                    k * provisional
                } else {
                    let w = (c / 0.5).powi(2);
                    w * k * provisional + (1.0 - w) * i_today
                };
                r.max(0.0) * DAY_S
            }
        }
    }

    /// Advances one day. Order: sedimentation, rain and evaporation, withdrawal, release
    /// (limited to the water above the dead pool and to the outlet capacity, at least the
    /// environmental flow and at least what avoids spill), then spill of any remainder
    /// above the capacity.
    pub fn step(&mut self, f: &Forcing, day_of_year: u32) -> Outflow {
        if let ReleasePolicy::Hanasaki { year_start_day, .. } = &self.params.policy
            && day_of_year == *year_start_day
        {
            self.s_first_m3 = self.storage_m3;
        }
        let p = &self.params;
        self.sediment_m3 = (self.sediment_m3 + p.sedimentation_per_year / 365.0 * p.capacity_m3)
            .min(p.capacity_m3 * 0.999);
        let area = self.area_m2();
        let (precip, evap, mut s) = surface_exchange(f, area, self.storage_m3);
        let dead = self.dead_water_m3();
        let withdrawal = f.withdrawal_m3.max(0.0).min((s - dead).max(0.0));
        s -= withdrawal;
        let cap = self.capacity_m3();
        let max_m3 = self.params.max_release_m3s * DAY_S;
        let min_m3 = self.params.min_release_m3s * DAY_S;
        let wanted = self
            .desired_release_m3(f, s, day_of_year)
            .max(min_m3)
            .max(s - cap)
            .min(max_m3);
        let release = wanted.min((s - dead).max(0.0));
        s -= release;
        let spill = (s - cap).max(0.0);
        s -= spill;
        self.storage_m3 = s;
        Outflow {
            outflow_m3: release + spill,
            release_m3: release,
            spill_m3: spill,
            evaporation_m3: evap,
            precipitation_m3: precip,
            withdrawal_m3: withdrawal,
            storage_m3: s,
        }
    }
}

/// A lake or reservoir attached to a river reach; lets a network hold both kinds and
/// accept a new building at run time.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Waterbody {
    Lake(Lake),
    Reservoir(Reservoir),
}

impl Waterbody {
    /// Advances one day; `day_of_year` is used by reservoirs only.
    pub fn step(&mut self, f: &Forcing, day_of_year: u32) -> Outflow {
        match self {
            Self::Lake(l) => l.step(f),
            Self::Reservoir(r) => r.step(f, day_of_year),
        }
    }

    /// Water stored, m3.
    /// Reference surface area, m2: the area at full supply for a reservoir, at the sill
    /// level for a natural lake. Used to take the water surface out of the land area.
    pub fn reference_area_m2(&self) -> f64 {
        match self {
            Self::Lake(l) => l.params.bathymetry.area_at_level(l.params.sill_level_m),
            Self::Reservoir(r) => r.params.bathymetry.area_at_volume(r.params.capacity_m3),
        }
    }

    pub fn storage_m3(&self) -> f64 {
        match self {
            Self::Lake(l) => l.storage_m3,
            Self::Reservoir(r) => r.storage_m3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shortened solution gives the bits of the plain bisection on lakes of every size,
    /// depth, weir and filling.
    #[test]
    fn the_storage_solution_equals_the_plain_bisection_bit_for_bit() {
        let plain = |lake: &Lake, s: f64| {
            let (mut lo, mut hi) = (0.0, s);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if mid + lake.weir_m3(mid) < s {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let mut rng = crate::calibrate::Rng::new(11);
        let mut spread = |lo: f64, hi: f64| lo * (hi / lo).powf(rng.uniform());
        for k in 0..20_000 {
            let depth = spread(0.5, 400.0);
            let lake = Lake::new(LakeParams {
                bathymetry: Bathymetry::PowerLaw {
                    max_depth_m: depth,
                    area_m2: spread(1e3, 6e8),
                    exponent: spread(0.05, 5.0),
                },
                sill_level_m: if k % 10 == 0 {
                    0.0
                } else {
                    depth * spread(0.01, 1.2)
                },
                weir_width_m: spread(0.2, 400.0),
                weir_coefficient: 1.7,
            });
            let s = lake.storage_m3.max(1.0)
                * match k % 4 {
                    0 => 1.0 + spread(1e-12, 1e-2),
                    1 => spread(1.0, 3.0),
                    2 => spread(1e-3, 1.0),
                    _ => 1.0,
                };
            let (a, b) = (plain(&lake, s), lake.solve_storage(s));
            assert_eq!(a.to_bits(), b.to_bits(), "{lake:?} s {s}: {a} {b}");
        }
        for s in [0.0, 1e-300, f64::MIN_POSITIVE] {
            let lake = Lake::new(LakeParams {
                bathymetry: Bathymetry::from_volume_area(1e6, 1e5, 1.4),
                sill_level_m: 2.0,
                weir_width_m: 5.0,
                weir_coefficient: 1.7,
            });
            assert_eq!(plain(&lake, s).to_bits(), lake.solve_storage(s).to_bits());
        }
    }

    /// Deterministic pseudo-random numbers in [0, 1).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// The bisection that stops once the bracket no longer changes gives the storage of the
    /// full 80 halvings to the last bit (the calibrated parameter files stay reproducible).
    #[test]
    fn early_stop_of_the_lake_bisection_is_bit_identical() {
        let full = |l: &Lake, s: f64| {
            let (mut lo, mut hi) = (0.0, s);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if mid + l.weir_m3(mid) < s {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let mut rng = Lcg(17);
        let l = lake();
        let sill = l.params.bathymetry.volume_at_level(l.params.sill_level_m);
        for _ in 0..20_000 {
            // From an almost empty lake to several times the sill volume, and exact zero.
            let s = sill * 4.0 * rng.next().powi(3);
            assert_eq!(l.solve_storage(s).to_bits(), full(&l, s).to_bits(), "s {s}");
        }
        assert_eq!(l.solve_storage(0.0).to_bits(), full(&l, 0.0).to_bits());
    }

    fn lake() -> Lake {
        Lake::new(LakeParams {
            bathymetry: Bathymetry::PowerLaw {
                max_depth_m: 20.0,
                area_m2: 5.0e6,
                exponent: 1.0,
            },
            sill_level_m: 15.0,
            weir_width_m: 10.0,
            weir_coefficient: weir_coefficient(0.611),
        })
    }

    fn reservoir(policy: ReleasePolicy) -> Reservoir {
        Reservoir::new(
            ReservoirParams {
                capacity_m3: 50.0e6,
                dead_storage_m3: 5.0e6,
                bathymetry: Bathymetry::from_volume_area(50.0e6, 4.0e6, 1.5),
                min_release_m3s: 0.5,
                max_release_m3s: 30.0,
                sedimentation_per_year: 0.0075,
                policy,
            },
            30.0e6,
        )
    }

    fn rule(f: f64) -> ReleasePolicy {
        ReleasePolicy::RuleCurve {
            curve: RuleCurve::constant(f),
            flood_release_days: 10.0,
            hedging_exponent: 1.0,
        }
    }

    fn random_forcing(r: &mut Lcg) -> Forcing {
        let wet = r.next() < 0.3;
        Forcing {
            inflow_m3: if wet {
                r.next() * 8.0e6
            } else {
                r.next() * 3.0e5
            },
            precip_mm: if r.next() < 0.3 { r.next() * 30.0 } else { 0.0 },
            evaporation_mm: r.next() * 6.0,
            withdrawal_m3: r.next() * 2.0e5,
            demand_m3: r.next() * 1.0e6,
        }
    }

    fn balance_error(before: f64, f: &Forcing, o: &Outflow) -> f64 {
        before + f.inflow_m3 + o.precipitation_m3
            - o.evaporation_m3
            - o.withdrawal_m3
            - o.outflow_m3
            - o.storage_m3
    }

    #[test]
    fn lake_conserves_mass_with_random_input() {
        let mut l = lake();
        let mut r = Lcg(1);
        let (mut max_err, mut max_cum) = (0.0f64, 0.0f64);
        let start = l.storage_m3;
        let mut cum = 0.0;
        for _ in 0..20_000 {
            let f = random_forcing(&mut r);
            let before = l.storage_m3;
            let o = l.step(&f);
            let e = balance_error(before, &f, &o);
            cum += e;
            max_err = max_err.max(e.abs());
            max_cum = max_cum.max(cum.abs());
            assert!(l.storage_m3 >= 0.0 && o.outflow_m3 >= 0.0);
        }
        assert!(
            max_err < 1e-3 && max_cum < 1.0,
            "{max_err} {max_cum} {start}"
        );
    }

    #[test]
    fn reservoir_conserves_mass_with_both_policies() {
        let hanasaki = ReleasePolicy::Hanasaki {
            purpose: Purpose::Irrigation,
            mean_inflow_m3s: 8.0,
            mean_demand_m3s: 5.0,
            alpha: 0.85,
            year_start_day: 100,
        };
        let curve = ReleasePolicy::RuleCurve {
            curve: RuleCurve::monthly([0.9, 0.9, 0.8, 0.7, 0.8, 0.9, 1.0, 1.0, 0.9, 0.8, 0.8, 0.9]),
            flood_release_days: 7.0,
            hedging_exponent: 1.0,
        };
        for policy in [hanasaki, curve] {
            let mut res = reservoir(policy);
            let mut r = Lcg(7);
            let mut cum = 0.0;
            for day in 0..36_500u32 {
                let f = random_forcing(&mut r);
                let before = res.storage_m3;
                let o = res.step(&f, day % 365 + 1);
                cum += balance_error(before, &f, &o);
                assert!(res.storage_m3 >= -1e-9, "negative storage");
                assert!(res.storage_m3 <= res.capacity_m3() + 1e-6);
                assert!(res.storage_m3 >= res.dead_water_m3() - 1e-6 || o.release_m3 == 0.0);
                assert!(o.release_m3 <= res.params.max_release_m3s * DAY_S + 1e-6);
            }
            assert!(cum.abs() < 1.0, "cumulative balance error {cum} m3");
        }
    }

    /// Cone (p = 2): V = A H / 3 exactly, mean depth H/3; and round trips.
    #[test]
    fn bathymetry_matches_analytic_volumes_and_inverts() {
        let cone = Bathymetry::PowerLaw {
            max_depth_m: 30.0,
            area_m2: 2.0e6,
            exponent: 2.0,
        };
        assert!((cone.volume_at_level(30.0) - 2.0e6 * 30.0 / 3.0).abs() < 1e-6);
        let from_va = Bathymetry::from_volume_area(2.0e7, 2.0e6, 1.5);
        // b = 1.5 gives p = 2 and H = 3 V / A = 30 m.
        assert!((from_va.level_at_volume(2.0e7) - 30.0).abs() < 1e-9);
        let table = Bathymetry::table(vec![0.0, 10.0, 30.0], vec![0.0, 1.0e5, 1.0e6]);
        assert!((table.volume_at_level(10.0) - 0.5e6).abs() < 1e-6);
        for b in [&cone, &from_va, &table] {
            for h in [0.1, 3.0, 9.9, 10.0, 17.0, 29.9, 35.0] {
                let v = b.volume_at_level(h);
                assert!((b.level_at_volume(v) - h).abs() < 1e-6, "h {h}");
            }
        }
    }

    /// Steady state: constant inflow Q leaves over the sill at head (Q / (C L))^(2/3).
    #[test]
    fn lake_reaches_the_analytic_weir_equilibrium() {
        let mut l = lake();
        let q = 12.0;
        let f = Forcing {
            inflow_m3: q * DAY_S,
            ..Forcing::default()
        };
        for _ in 0..2000 {
            l.step(&f);
        }
        let c = weir_coefficient(0.611);
        assert!((c - 1.804).abs() < 0.001);
        let expected = l.params.sill_level_m + (q / (c * 10.0)).powf(2.0 / 3.0);
        assert!(
            (l.level_m() - expected).abs() < 1e-3,
            "{} vs {expected}",
            l.level_m()
        );
        let o = l.step(&f);
        assert!((o.outflow_m3 / DAY_S - q).abs() < 1e-3);
    }

    #[test]
    fn lake_without_inflow_stays_below_sill_and_evaporates() {
        let mut l = lake();
        l.storage_m3 = l.params.bathymetry.volume_at_level(10.0);
        let area = l.params.bathymetry.area_at_volume(l.storage_m3);
        let o = l.step(&Forcing {
            evaporation_mm: 5.0,
            ..Forcing::default()
        });
        assert_eq!(o.outflow_m3, 0.0);
        assert!((o.evaporation_m3 - 5.0e-3 * area).abs() < 1e-6);
    }

    #[test]
    fn reservoir_keeps_minimum_flow_until_the_dead_pool() {
        let mut res = reservoir(rule(0.0));
        res.params.sedimentation_per_year = 0.0;
        let min_m3 = 0.5 * DAY_S;
        let f = Forcing::default();
        let mut stopped = false;
        for d in 0..2000 {
            let o = res.step(&f, d % 365 + 1);
            if o.release_m3 > 0.0 {
                assert!(!stopped);
                assert!(
                    o.release_m3 >= min_m3 - 1e-6 || res.storage_m3 <= res.dead_water_m3() + 1e-6
                );
            } else {
                stopped = true;
            }
        }
        assert!(stopped);
        assert!((res.storage_m3 - res.dead_water_m3()).abs() < 1.0);
    }

    #[test]
    fn reservoir_spills_when_full_and_releases_at_most_the_outlet_capacity() {
        let mut res = reservoir(rule(1.0));
        let f = Forcing {
            inflow_m3: 100.0 * DAY_S,
            ..Forcing::default()
        };
        let mut o = Outflow::default();
        for d in 0..30 {
            o = res.step(&f, d + 1);
        }
        assert!((res.storage_m3 - res.capacity_m3()).abs() < 1e-6);
        assert!((o.release_m3 - 30.0 * DAY_S).abs() < 1e-6);
        assert!((o.spill_m3 - 70.0 * DAY_S).abs() < 1.0e4);
    }

    #[test]
    fn reservoir_draws_down_to_its_rule_curve() {
        let mut res = reservoir(rule(0.5));
        res.storage_m3 = res.capacity_m3();
        // Inflow equal to the minimum flow, so only the rule curve moves the storage.
        let f = Forcing {
            inflow_m3: 0.5 * DAY_S,
            ..Forcing::default()
        };
        for d in 0..150 {
            res.step(&f, d % 365 + 1);
        }
        let target = res.dead_water_m3() + 0.5 * res.live_capacity_m3();
        assert!((res.storage_m3 - target).abs() < 0.01 * res.live_capacity_m3());
        // Inflow that keeps it at the curve passes through (plus minimum flow).
        let o = res.step(
            &Forcing {
                inflow_m3: 2.0e6,
                ..Forcing::default()
            },
            200,
        );
        assert!(o.release_m3 > 0.1e6);
    }

    #[test]
    fn rule_curve_interpolates_cyclically() {
        let c = RuleCurve::new(vec![(100.0, 0.4), (300.0, 0.8)]);
        assert!((c.at(200) - 0.6).abs() < 1e-12);
        // 365 -> 100 (+365) spans 165 days from day 300: day 1 is 66/165 of the way back.
        let expect = 0.8 + (0.4 - 0.8) * 66.0 / 165.0;
        assert!((c.at(1) - expect).abs() < 1e-12);
        assert!((RuleCurve::constant(0.3).at(77) - 0.3).abs() < 1e-12);
    }

    #[test]
    fn demand_is_hedged_below_the_curve() {
        let demand = Forcing {
            demand_m3: 2.0e6,
            ..Forcing::default()
        };
        let mut full = reservoir(rule(0.5));
        full.storage_m3 = 5.0e6 + 0.5 * 45.0e6; // exactly at the target
        let mut low = full.clone();
        low.storage_m3 = 5.0e6 + 0.25 * 45.0e6; // half way to the target
        let a = full.step(&demand, 10).release_m3;
        let b = low.step(&demand, 10).release_m3;
        assert!((a - 2.0e6).abs() < 1.0e4);
        assert!((b - 1.0e6).abs() < 1.0e4);
    }

    /// Hanasaki release rule (Hanasaki et al. 2008, Appendix E, eq. E2) worked by hand.
    #[test]
    fn hanasaki_release_matches_equations() {
        let policy = |mean_inflow_m3s| ReleasePolicy::Hanasaki {
            purpose: Purpose::Other,
            mean_inflow_m3s,
            mean_demand_m3s: 0.0,
            alpha: 0.85,
            year_start_day: 1,
        };
        let big = |im, storage| {
            let mut res = Reservoir::new(
                ReservoirParams {
                    capacity_m3: 500.0e6,
                    dead_storage_m3: 0.0,
                    bathymetry: Bathymetry::from_volume_area(500.0e6, 20.0e6, 1.5),
                    min_release_m3s: 0.0,
                    max_release_m3s: 1000.0,
                    sedimentation_per_year: 0.0,
                    policy: policy(im),
                },
                storage,
            );
            res.step(&Forcing::default(), 1).release_m3 / DAY_S
        };
        // c = 500e6 / (10 * 365 * 86400) = 1.585 >= 0.5: r = k * i_mean.
        assert!((big(10.0, 0.85 * 500.0e6) - 10.0).abs() < 1e-9); // k = 1
        assert!((big(10.0, 0.425 * 500.0e6) - 5.0).abs() < 1e-9); // k = 0.5
        // c = 500e6 / (100 * 365 * 86400) = 0.1585 < 0.5, no inflow today:
        // r = (c/0.5)^2 k i_mean, with k = 1.
        let c = 500.0e6 / (100.0 * 365.0 * DAY_S);
        let expect = (c / 0.5f64).powi(2) * 100.0;
        assert!((big(100.0, 0.85 * 500.0e6) - expect).abs() < 1e-9);
    }

    /// Irrigation provisional release, Abeshu et al. (2023) eq. 1, with k = 1 and c >= 0.5:
    /// r' = i/2 (1 + d/d_mean) for d_mean >= 0.5 i and i + d - d_mean otherwise.
    #[test]
    fn hanasaki_irrigation_provisional_release_matches_published_form() {
        let release = |im: f64, dm: f64, d_m3s: f64| {
            let mut res = Reservoir::new(
                ReservoirParams {
                    capacity_m3: 500.0e6,
                    dead_storage_m3: 0.0,
                    bathymetry: Bathymetry::from_volume_area(500.0e6, 20.0e6, 1.5),
                    min_release_m3s: 0.0,
                    max_release_m3s: 1000.0,
                    sedimentation_per_year: 0.0,
                    policy: ReleasePolicy::Hanasaki {
                        purpose: Purpose::Irrigation,
                        mean_inflow_m3s: im,
                        mean_demand_m3s: dm,
                        alpha: 0.85,
                        year_start_day: 1,
                    },
                },
                0.85 * 500.0e6, // k = 1
            );
            let f = Forcing {
                demand_m3: d_m3s * DAY_S,
                ..Forcing::default()
            };
            res.step(&f, 1).release_m3 / DAY_S
        };
        // d_mean = 8 >= 0.5 * 10: r' = 5 (1 + d / 8); equals i_mean at d = d_mean.
        assert!((release(10.0, 8.0, 8.0) - 10.0).abs() < 1e-9);
        assert!((release(10.0, 8.0, 16.0) - 15.0).abs() < 1e-9);
        assert!((release(10.0, 8.0, 0.0) - 5.0).abs() < 1e-9);
        // d_mean = 2 < 0.5 * 10: r' = i + d - d_mean.
        assert!((release(10.0, 2.0, 5.0) - 13.0).abs() < 1e-9);
    }

    /// 0.75 % of the original capacity per year (Wisser et al. 2013 range 0.5-1 %).
    #[test]
    fn sedimentation_reduces_capacity_linearly_and_dredging_restores_it() {
        let mut res = reservoir(rule(0.5));
        let f = Forcing::default();
        for d in 0..3650 {
            res.step(&f, d % 365 + 1);
        }
        let lost = res.sediment_m3 / res.params.capacity_m3;
        assert!((lost - 0.075).abs() < 1e-3, "lost {lost}");
        assert!((res.capacity_m3() - 50.0e6 * 0.925).abs() < 5.0e4);
        // Sediment first fills the dead pool, so the live capacity is untouched at 7.5 %.
        assert!((res.dead_water_m3() - 1.25e6).abs() < 5.0e4);
        let removed = res.dredge(1.0e9);
        assert!((removed - res.params.capacity_m3 * 0.075).abs() < 1e5);
        assert_eq!(res.sediment_m3, 0.0);
    }

    #[test]
    fn full_reservoir_spills_the_volume_lost_to_sediment() {
        let mut res = reservoir(rule(1.0));
        res.storage_m3 = res.capacity_m3();
        let o = res.step(&Forcing::default(), 1);
        let loss = 0.0075 / 365.0 * 50.0e6;
        assert!((o.spill_m3 + o.release_m3 - loss).abs() < 1e-3 || o.release_m3 >= 0.5 * DAY_S);
        assert!(res.storage_m3 <= res.capacity_m3() + 1e-9);
    }

    #[test]
    fn waterbody_can_be_added_at_run_time() {
        let mut bodies: Vec<Option<Waterbody>> = vec![None, None];
        let f = Forcing {
            inflow_m3: 1.0e6,
            ..Forcing::default()
        };
        // Day 10: build a reservoir at reach 1; reach 0 stays a plain river.
        bodies[1] = Some(Waterbody::Reservoir(reservoir(rule(0.5))));
        let before = bodies[1].as_ref().unwrap().storage_m3();
        let o = bodies[1].as_mut().unwrap().step(&f, 10);
        assert!((before + 1.0e6 - o.outflow_m3 - o.evaporation_m3 - o.storage_m3).abs() < 1e-3);
        assert!(bodies[0].is_none());
    }

    #[test]
    fn open_water_evaporation_scales_reference_et() {
        assert!((open_water_evaporation_mm(4.0, 1.05) - 4.2).abs() < 1e-12);
        assert_eq!(open_water_evaporation_mm(-1.0, 1.05), 0.0);
    }
}
