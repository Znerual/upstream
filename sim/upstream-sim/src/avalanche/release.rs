//! Avalanches that reach a transport link (`docs/research/avalanche.md`, sections 14 and 15).
//!
//! 1. **Rate** of a unit and day: `exp(base + area_exponent ln(km2) + province + sum(weight (x - mean) / sd))`, the expected number of days with
//!    a recorded avalanche in a unit, fitted to the event cadastre. The sums of 15 and 30 days count as **local return periods** (Gumbel law
//!    of the winter maxima of the unit): for the avalanches of February 1999 the three-day sum was "not the appropriate predictor" (Schweizer
//!    et al. 2009, Cold Reg. Sci. Technol. 59, 234, section 4), and the sum of 30 days had 80 to 100 years.
//! 2. **Clusters**: a factor with mean 1 for the winter, one for five days in the whole country and one for five days in a warning region (gamma laws).
//! 3. **Reach**: a link in the open crosses mapped avalanche paths. The rate of a unit counts with the share of its release terrain in them.
//! 4. **Closure**: a line is closed on a warning, more often than an avalanche reaches it; `closures_per_release` is that ratio.
//!
//! All numbers are drawn from the seed and the day, never from a running stream, so the order of links and days does not matter.

use std::collections::BTreeMap;

use super::danger::RegionMeans;
use super::{Cell, DayOf, fast};

/// Features of the law, in the order of [`features`].
pub const FEATURES: [&str; 16] = [
    "snow_1d",
    "snow_3d",
    "snow_30d",
    "depth",
    "season_sin",
    "season_cos",
    "rain_root",
    "wet",
    "natural_mean",
    "skier_mean",
    "skier_worst",
    "persistent",
    "period_15d",
    "period_30d",
    "load",
    "extent_load",
];
/// Days of snowfall that a unit remembers.
const DAYS: usize = 30;
/// Days that share a storm.
pub(super) const STORM_DAYS: i64 = 5;
/// Longest return period told apart, years.
const LONGEST_PERIOD: f64 = 1e4;

/// Fitted numbers of a region (`[release]` of its `avalanche.toml`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseParams {
    pub base: f64,
    pub area_exponent: f64,
    /// Units with less release terrain give none, km2.
    pub min_unit_km2: f64,
    /// Return period of the 30-day sum from which a unit counts to the extent of a situation, years.
    pub extent_years: f64,
    /// Variance of the factors of a winter, a storm in the country and a storm in a group of regions.
    pub winter_variance: f64,
    pub storm_variance: f64,
    pub group_variance: f64,
    pub closures_per_release: f64,
    /// Added to `base` by the start of the name of the group.
    pub provinces: BTreeMap<String, f64>,
    /// Mean, standard deviation and weight by feature.
    pub features: BTreeMap<String, [f64; 3]>,
}

/// Snowfall that a unit gets once in a number of years: Gumbel law of the largest sum of a winter, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gumbel {
    pub location: f64,
    pub scale: f64,
}

impl Gumbel {
    /// From the largest values of many winters, by their mean and standard deviation.
    pub fn fit(maxima: &[f64]) -> Self {
        let n = maxima.len().max(1) as f64;
        let mean = maxima.iter().sum::<f64>() / n;
        let variance = maxima.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        let scale = (6.0 * variance).sqrt() / std::f64::consts::PI;
        Self {
            location: mean - std::f64::consts::EULER_GAMMA * scale,
            scale,
        }
    }

    /// Return period of a sum, years.
    pub fn years(&self, x: f64) -> f64 {
        let z = ((x - self.location) / self.scale).clamp(-5.0, 50.0);
        let above = 1.0 - fast::exp(-fast::exp(-z));
        1.0 / above.max(1.0 / LONGEST_PERIOD)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Unit {
    unit: usize,
    /// Cells with their share of the release terrain.
    cells: Vec<(usize, f64)>,
    km2: f64,
    group: usize,
    /// Logarithm of the rate at mean features.
    base: f64,
    sums: [Gumbel; 2],
}

/// A transport link by its name in the tables, and its units (position, share of their release terrain).
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub id: String,
    units: Vec<(usize, f64)>,
}

/// A link that is closed because of avalanches from a day on. The transport model draws how long.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LinkClosure {
    pub day: DayOf,
    /// Position in [`Release::links`].
    pub link: usize,
}

/// Release and reach of a country.
#[derive(Clone, Debug)]
pub struct Release {
    params: ReleaseParams,
    /// Months of the danger level, for which the law is fitted; no release in the others.
    months: Vec<u32>,
    terms: [[f64; 3]; FEATURES.len()],
    units: Vec<Unit>,
    links: Vec<Link>,
    seed: u64,
    /// Snowfall of the last [`DAYS`] days by unit, the newest last.
    snow: Vec<Vec<f64>>,
}

crate::snapshot! { Release {
    saved { snow: Vec<Vec<f64>> }
    fixed { params, months, terms, units, links, seed }
} }

/// Sixty-four random bits of a seed and keys (SplitMix64, Steele et al. 2014).
fn bits(seed: u64, keys: &[u64]) -> u64 {
    keys.iter().fold(seed, |s, k| {
        let mut z = (s ^ k).wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    })
}

/// Uniform number above 0 and below 1.
pub(super) fn uniform(seed: u64, keys: &[u64]) -> f64 {
    ((bits(seed, keys) >> 12) as f64 + 0.5) / (1u64 << 52) as f64
}

/// Gamma number with mean 1 (Marsaglia and Tsang 2000, ACM Trans. Math. Softw. 26, 363; shapes below 1 with their section 6).
pub(super) fn gamma(seed: u64, keys: &[u64], variance: f64) -> f64 {
    if variance <= 0.0 {
        return 1.0;
    }
    let own = bits(seed, keys);
    let shape = 1.0 / variance;
    let d = if shape < 1.0 { shape + 1.0 } else { shape } - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    let mut k = 0;
    let mut next = || {
        k += 1;
        uniform(own, &[k])
    };
    let mut value = loop {
        // Normal number by the polar method (Marsaglia and Bray 1964).
        let x = loop {
            let (a, b) = (2.0 * next() - 1.0, 2.0 * next() - 1.0);
            let s = a * a + b * b;
            if s > 0.0 && s < 1.0 {
                break a * (-2.0 * fast::ln(s) / s).sqrt();
            }
        };
        let v = (1.0 + c * x).powi(3);
        if v > 0.0 && fast::ln(next()) < 0.5 * x * x + d - d * v + d * fast::ln(v) {
            break d * v;
        }
    };
    if shape < 1.0 {
        value *= fast::exp(fast::ln(next()) / shape);
    }
    value / shape
}

/// Number of a day, without gaps from year to year, for the blocks of a storm.
pub(super) fn day_number(day: DayOf) -> i64 {
    let y = i64::from(day.year) - 1;
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + i64::from(day.day_of_year)
}

/// Return periods and sums of a unit on a day.
struct Load {
    sums: [f64; 3],
    years: [f64; 2],
}

/// The numbers of a unit that the law takes.
fn features(day_of_year: u32, m: &RegionMeans, l: &Load, extent: f64) -> [f64; FEATURES.len()] {
    let log = |x: f64| fast::ln(1.0 + x);
    let angle = 2.0 * std::f64::consts::PI * f64::from(day_of_year) / 365.25;
    let (three, thirty) = (log(l.sums[0] / 10.0), fast::ln(l.years[1]));
    [
        log(m.new_snow / 10.0),
        three,
        log(l.sums[2] / 50.0),
        log(5.0 * m.depth),
        angle.sin(),
        angle.cos(),
        m.rain.sqrt(),
        m.wet,
        m.natural_mean,
        m.skier_mean,
        m.skier_worst,
        m.persistent,
        fast::ln(l.years[0]),
        thirty,
        three * thirty,
        extent * three,
    ]
}

impl Release {
    pub const UNITS: &'static str = "unit,group,snow_15d_mm,scale_15d_mm,snow_30d_mm,scale_30d_mm";
    pub const LINKS: &'static str = "link,unit,share";
    pub const FILES: [&'static str; 2] = ["release_units.csv", "link_release.csv"];

    /// `months` of [`super::Params`], `cells` of [`super::Avalanches::cells`] and the texts of [`Release::FILES`].
    pub fn new(
        params: ReleaseParams,
        months: &[u32],
        cells: &[Cell],
        texts: [&str; 2],
        seed: u64,
    ) -> Result<Self, String> {
        let mut terms = [[0.0; 3]; FEATURES.len()];
        for (term, name) in terms.iter_mut().zip(FEATURES) {
            *term = *params
                .features
                .get(name)
                .ok_or(format!("release: feature {name} is missing"))?;
            if term[1] <= 0.0 {
                return Err(format!("release: the deviation of {name} must be positive"));
            }
        }
        if params.features.len() != FEATURES.len() {
            return Err("release: unknown feature".into());
        }
        let [unit_file, link_file] = Self::FILES;
        let table = |text: &str, file: &str, header: &str| -> Result<Vec<Vec<String>>, String> {
            let mut lines = text.lines();
            if lines.next() != Some(header) {
                return Err(format!("{file}: the header must be {header}"));
            }
            let n = header.split(',').count();
            lines
                .map(|l| {
                    let v: Vec<String> = l.split(',').map(str::to_string).collect();
                    (v.len() == n).then_some(v).ok_or(format!("{file}: {l}"))
                })
                .collect()
        };
        let number = |x: &str, file: &str| -> Result<f64, String> {
            x.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(format!("{file}: {x}"))
        };
        let (mut units, mut groups): (Vec<Unit>, Vec<String>) = (Vec::new(), Vec::new());
        for row in table(texts[0], unit_file, Self::UNITS)? {
            let v = |k: usize| number(&row[k], unit_file);
            let unit = v(0)? as usize;
            let own: Vec<(usize, f64)> = cells
                .iter()
                .enumerate()
                .filter(|(_, c)| c.unit == unit)
                .map(|(k, c)| (k, c.release_km2.iter().sum()))
                .collect();
            let km2: f64 = own.iter().map(|c| c.1).sum();
            if km2 <= params.min_unit_km2 {
                continue;
            }
            if units.last().is_some_and(|u: &Unit| u.unit >= unit) {
                return Err(format!("{unit_file}: rows must be sorted by unit"));
            }
            let sums = [(2, 3), (4, 5)].map(|(a, b)| Ok::<_, String>((v(a)?, v(b)?)));
            let [short, long] = sums;
            let gumbel = |(location, scale): (f64, f64)| Gumbel { location, scale };
            let sums = [gumbel(short?), gumbel(long?)];
            if sums.iter().any(|g| g.scale <= 0.0) {
                return Err(format!(
                    "{unit_file}: unit {unit}: the scale must be positive"
                ));
            }
            let group = groups.iter().position(|g| *g == row[1]).unwrap_or_else(|| {
                groups.push(row[1].clone());
                groups.len() - 1
            });
            let province = params
                .provinces
                .iter()
                .find(|(p, _)| row[1].starts_with(p.as_str()))
                .map_or(0.0, |(_, x)| *x);
            units.push(Unit {
                unit,
                cells: own.iter().map(|(k, a)| (*k, a / km2)).collect(),
                km2,
                group,
                base: params.base + params.area_exponent * km2.ln() + province,
                sums,
            });
        }
        let mut links: Vec<Link> = Vec::new();
        for row in table(texts[1], link_file, Self::LINKS)? {
            let unit = number(&row[1], link_file)? as usize;
            let share = number(&row[2], link_file)?;
            if !(0.0..=1.0).contains(&share) {
                return Err(format!("{link_file}: share {share}"));
            }
            if links.last().is_none_or(|l| l.id != row[0]) {
                if links.iter().any(|l| l.id == row[0]) {
                    return Err(format!("{link_file}: rows must be sorted by link"));
                }
                links.push(Link {
                    id: row[0].clone(),
                    units: Vec::new(),
                });
            }
            // Units with little release terrain have no rate.
            if let (Ok(k), Some(l)) = (
                units.binary_search_by_key(&unit, |u| u.unit),
                links.last_mut(),
            ) {
                l.units.push((k, share));
            }
        }
        Ok(Self {
            snow: vec![vec![0.0; DAYS]; units.len()],
            params,
            months: months.to_vec(),
            terms,
            units,
            links,
            seed,
        })
    }

    /// Links that cross avalanche paths in the open.
    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// Units with a rate, in the order of [`Release::rates`].
    pub fn units(&self) -> impl Iterator<Item = usize> + '_ {
        self.units.iter().map(|u| u.unit)
    }

    /// Expected days with an avalanche in every unit, without the clusters. `means` holds the cells of the day (none in summer: 0).
    pub fn rates(&mut self, day: DayOf, means: &[RegionMeans]) -> Vec<f64> {
        if means.is_empty() {
            self.snow.iter_mut().for_each(|s| s.fill(0.0));
            return vec![0.0; self.units.len()];
        }
        let of_unit: Vec<(RegionMeans, Load)> = self
            .units
            .iter()
            .zip(&mut self.snow)
            .map(|(u, snow)| {
                let m = RegionMeans::mix(u.cells.iter().map(|(c, w)| (*w, &means[*c])));
                snow.rotate_left(1);
                snow[DAYS - 1] = m.new_snow;
                let sums = [3, 15, 30].map(|n| snow[DAYS - n..].iter().sum::<f64>());
                let years = [u.sums[0].years(sums[1]), u.sums[1].years(sums[2])];
                (m, Load { sums, years })
            })
            .collect();
        if !self.months.contains(&day.month) {
            return vec![0.0; self.units.len()];
        }
        let all: f64 = self.units.iter().map(|u| u.km2).sum();
        let extreme = self.units.iter().zip(&of_unit);
        let extreme = extreme.filter(|(_, (_, l))| l.years[1] >= self.params.extent_years);
        let extent = extreme.map(|(u, _)| u.km2).sum::<f64>() / all.max(1e-9);
        self.units
            .iter()
            .zip(&of_unit)
            .map(|(u, (m, l))| {
                let x = features(day.day_of_year, m, l, extent);
                let e = x.iter().zip(&self.terms);
                let e = u.base + e.map(|(x, [mean, sd, w])| w * (x - mean) / sd).sum::<f64>();
                fast::exp(e.clamp(-30.0, 0.0))
            })
            .collect()
    }

    /// The links that are closed on a day. `each_link` gets the chance of every link.
    pub fn step(
        &mut self,
        day: DayOf,
        means: &[RegionMeans],
        mut each_link: impl FnMut(usize, f64),
    ) -> Vec<LinkClosure> {
        let rates = self.rates(day, means);
        if means.is_empty() || self.links.is_empty() {
            return Vec::new();
        }
        let p = &self.params;
        let winter = (day.year + i32::from(day.month >= 9)) as u64;
        let storm = day_number(day).div_euclid(STORM_DAYS) as u64;
        let common = gamma(self.seed, &[1, winter], p.winter_variance)
            * gamma(self.seed, &[2, storm], p.storm_variance);
        let mut groups: BTreeMap<usize, f64> = BTreeMap::new();
        let mut out = Vec::new();
        for (k, link) in self.links.iter().enumerate() {
            let expected: f64 = link
                .units
                .iter()
                .map(|&(u, share)| {
                    let group = self.units[u].group;
                    let own = *groups.entry(group).or_insert_with(|| {
                        gamma(self.seed, &[3, storm, group as u64], p.group_variance)
                    });
                    share * rates[u] * own
                })
                .sum();
            let chance = 1.0 - fast::exp(-expected * common * p.closures_per_release);
            each_link(k, chance);
            // The name of the link, not its position: another link in the table changes no draw.
            let name = link.id.bytes().fold(0u64, |h, b| bits(h, &[u64::from(b)]));
            if uniform(self.seed, &[4, name, day_number(day) as u64]) < chance {
                out.push(LinkClosure { day, link: k });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Snapshot;

    fn release(variance: f64, factor: f64) -> Release {
        let params = ReleaseParams {
            base: -5.0,
            area_exponent: 1.0,
            min_unit_km2: 1.0,
            extent_years: 5.0,
            winter_variance: variance,
            storm_variance: variance,
            group_variance: variance,
            closures_per_release: factor,
            provinces: BTreeMap::from([("A-1".to_string(), 1.0)]),
            features: FEATURES
                .iter()
                .map(|f| {
                    (
                        f.to_string(),
                        [0.0, 1.0, f64::from(u8::from(*f == "snow_3d"))],
                    )
                })
                .collect(),
        };
        let cell = |unit, band, km2| Cell {
            unit,
            band,
            height_m: 2000.0,
            crest_wind: 4.0,
            release_km2: [km2; 4],
        };
        let cells = [
            cell(0, 0, 0.5),
            cell(0, 1, 1.5),
            cell(3, 0, 0.1),
            cell(5, 1, 1.0),
        ];
        let units = format!(
            "{}\n0,A-1-01,100,30,150,40\n3,A-1-02,100,30,150,40\n5,A-2-01,100,30,150,40\n",
            Release::UNITS
        );
        let links = format!(
            "{}\nrail:X,0,0.5\nrail:X,3,0.5\nroad:Y,5,0.1\n",
            Release::LINKS
        );
        Release::new(params, &[1, 2], &cells, [&units, &links], 11).unwrap()
    }

    fn day(k: u32) -> DayOf {
        DayOf {
            year: 2001,
            month: 1,
            day_of_year: 1 + k,
        }
    }

    fn snow(mm: f64) -> Vec<RegionMeans> {
        let m = RegionMeans {
            new_snow: mm,
            ..RegionMeans::default()
        };
        vec![m; 4]
    }

    #[test]
    fn return_periods_follow_the_gumbel_law() {
        let g = Gumbel {
            location: 100.0,
            scale: 30.0,
        };
        // The value of 100 years: location - scale ln(-ln(0.99)) = 238.0.
        assert!(
            (g.years(238.004) - 100.0).abs() < 0.1,
            "{}",
            g.years(238.004)
        );
        assert!(g.years(-1e6) >= 1.0 && g.years(1e9) <= LONGEST_PERIOD);
        let f = Gumbel::fit(&[80.0, 100.0, 120.0, 140.0]);
        assert!((f.scale - 22.360_68 * 0.779_70).abs() < 1e-3 && (f.location - 99.94).abs() < 0.02);
    }

    #[test]
    fn gamma_numbers_have_mean_one_and_the_variance() {
        for variance in [0.24, 0.96, 2.5] {
            let n = 40_000;
            let x: Vec<f64> = (0..n).map(|k| gamma(3, &[k], variance)).collect();
            let mean = x.iter().sum::<f64>() / n as f64;
            let v = x.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
            assert!(
                (mean - 1.0).abs() < 0.04 && (v / variance - 1.0).abs() < 0.1,
                "{mean} {v}"
            );
        }
        assert_eq!(gamma(3, &[1], 0.0), 1.0);
    }

    #[test]
    fn rates_rise_with_snow_area_and_province() {
        let mut r = release(0.0, 1.0);
        // Unit 3 has too little release terrain.
        assert_eq!(r.units().collect::<Vec<_>>(), [0, 5]);
        let calm = r.rates(day(0), &snow(0.0));
        assert!((calm[0] - (8f64.ln() + 1.0 - 5.0).exp()).abs() < 1e-9);
        assert!((calm[1] - (4f64.ln() - 5.0).exp()).abs() < 1e-9);
        let storm = r.rates(day(1), &snow(90.0));
        assert!((storm[1] / calm[1] - 10.0).abs() < 1e-6);
        // Summer forgets the snowfall.
        assert_eq!(r.rates(day(2), &[]), [0.0, 0.0]);
        assert!((r.rates(day(3), &snow(0.0))[1] - calm[1]).abs() < 1e-12);
        // No release outside the months of the law, but the snowfall counts later.
        let march = DayOf { month: 3, ..day(4) };
        assert_eq!(r.rates(march, &snow(90.0)), [0.0, 0.0]);
        assert!((r.rates(day(5), &snow(0.0))[1] / calm[1] - 10.0).abs() < 1e-6);
    }

    #[test]
    fn closures_come_as_often_as_the_rate_and_in_clusters() {
        // The link takes half of unit 0; 5 days a storm.
        let count = |variance: f64| {
            let mut r = release(variance, 0.2);
            let mut storms = Vec::new();
            for year in 1..4000 {
                let mut n = 0.0;
                for k in 0..5 {
                    let d = DayOf { year, ..day(k) };
                    n += r
                        .step(d, &snow(0.0), |_, _| {})
                        .iter()
                        .filter(|c| c.link == 0)
                        .count() as f64;
                }
                storms.push(n);
            }
            let mean = storms.iter().sum::<f64>() / storms.len() as f64;
            let v = storms.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / storms.len() as f64;
            (mean, v / mean)
        };
        let expected = 5.0 * (1.0 - (-0.2 * 0.5 * (8f64.ln() - 4.0).exp()).exp());
        let (mean, scatter) = count(0.0);
        assert!((mean / expected - 1.0).abs() < 0.12, "{mean} {expected}");
        let (_, clustered) = count(1.0);
        assert!(clustered > scatter + 0.05, "{clustered} {scatter}");
    }

    #[test]
    fn a_restored_release_draws_the_same() {
        let mut a = release(1.0, 30.0);
        for k in 0..20 {
            a.step(day(k), &snow(f64::from(k)), |_, _| {});
        }
        let mut b = release(1.0, 30.0);
        let bytes = rmp_serde::to_vec_named(&a.capture()).unwrap();
        b.restore(rmp_serde::from_slice(&bytes).unwrap()).unwrap();
        for k in 20..60 {
            let mm = f64::from(k % 7) * 10.0;
            assert_eq!(
                a.step(day(k), &snow(mm), |_, _| {}),
                b.step(day(k), &snow(mm), |_, _| {})
            );
        }
    }
}
