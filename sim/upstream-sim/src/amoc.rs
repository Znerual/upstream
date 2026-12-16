//! A weaker Atlantic overturning circulation (AMOC): a term of the regional climate beside the pattern
//! scaling of [`crate::climate_delta`].
//!
//! Pattern scaling ties every change of the weather to the global mean temperature. A collapse of the
//! AMOC does not follow it: the North Atlantic and Europe cool and dry while the global mean falls by
//! a few tenths of a kelvin only (van Westen et al. 2025, Hydrology and Earth System Sciences 29,
//! 6607-6630, Table 1). It is therefore a second, additive term with its own strength and its own
//! pattern. In CESM1 the two add up: a collapse changes the Alpine box by the same amount with
//! pre-industrial and with RCP4.5 forcing (`docs/modules/climate-game.md`).
//!
//! # Equations
//!
//! ```text
//! L(y)  = S w(x),  x = (y + 1/2 - y0) / D,  w(x) = x^2 (3 - 2 x), 0 <= x <= 1      [AmocRules::lost]
//! E     = max(0, L - c max(0, dT))                                                [AmocRules::extra]
//! T'    = T + a_m E
//! P'    = P exp(b_m E) u(T) / u(T')      ea' = ea es(T') / es(T) exp(h_m E)
//! R'    = R exp(r_m E)                   v'  = v exp(v_m E)                          [AmocPattern::perturb_day]
//! ```
//!
//! `L` is the share of the circulation that is lost in year `y`: `S` the final share, `y0` the year the
//! decline begins, `D` its length. `c dT` is the weakening that the pattern scaling contains already:
//! the CMIP6 models behind the patterns weaken their own AMOC as they warm, so a day that carries the
//! warming `dT` gets the rest only (no double counting). `a, b, h, r, v` are the changes of calendar
//! month `m` for the loss of the whole circulation, `u` the gauge correction of
//! [`crate::climate_delta::Undercatch`] that keeps the true precipitation when rain turns into snow.
//! Relative changes are exponential, so a day that carries `E1` and gets `E2 - E1` equals one that
//! gets `E2`: the previews of record days that the game has changed already rest on that.
//!
//! # Pattern
//!
//! [`fit`] derives it from model runs with the circulation weakened by fresh water and their
//! control runs: per model and calendar month the difference of the temperature and the logarithm
//! of the ratio of the precipitation, divided by the share of the circulation that the model lost
//! in the same years (linear in the loss). Models of one family are averaged first. The mean of the
//! families is smoothed with two harmonics of the year, because 50 years of one month of one run
//! leave several percent of noise in the precipitation.
//!
//! Units: temperature in K, precipitation in mm per day, shares of the circulation 0 to 1.

use serde::Deserialize;

use crate::{climate_delta::Undercatch, pet::saturation_vapour_pressure};

/// Values per day and unit of the forcing (precipitation, t_min, t_max, vapour pressure, solar
/// radiation, wind).
const VARS: usize = 6;

// ----- rules and time course --------------------------------------------------------------------

/// A collapse chosen by the player.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Collapse {
    /// Year in which the decline begins.
    pub onset_year: i32,
    /// Share of the circulation that is lost in the end, 0 to 1.
    pub strength: f64,
}

/// How well a value is known (the words of the other rule tables).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Sourced,
    Estimated,
    Derived,
}

/// A number with its status and source.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Value {
    pub value: f64,
    pub status: Status,
    pub source: String,
}

/// Ranges and defaults of the sandbox lever.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeverRules {
    pub strength_min: f64,
    pub strength_max: f64,
    pub strength_default: f64,
    pub year_default: i32,
    /// Last year in which a decline may begin.
    pub year_last: i32,
    /// What the player is told about the chance of it.
    pub probability: String,
    pub status: Status,
    pub source: String,
}

/// `regions/common/amoc.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmocRules {
    /// Strength of the present circulation at 26.5 N, Sv (display only).
    pub present_sv: Value,
    /// Years from the begin of the decline to its end.
    pub decline_years: Value,
    /// Share of the circulation that the warming patterns lose per K of global warming.
    pub contained_per_k: Value,
    pub lever: LeverRules,
}

impl AmocRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        let r: Self = toml::from_str(text).map_err(|e| format!("amoc.toml: {e}"))?;
        let l = &r.lever;
        let ok = r.present_sv.value > 0.0
            && r.decline_years.value >= 1.0
            && (0.0..1.0).contains(&r.contained_per_k.value)
            && 0.0 < l.strength_min
            && l.strength_min <= l.strength_default
            && l.strength_default <= l.strength_max
            && l.strength_max <= 1.0
            && l.year_default <= l.year_last
            && !l.probability.is_empty();
        let sources = [
            &r.present_sv.source,
            &r.decline_years.source,
            &r.contained_per_k.source,
            &l.source,
        ];
        if !ok || sources.iter().any(|s| s.trim().is_empty()) {
            return Err("amoc.toml: a value is out of range or has no source".into());
        }
        Ok(r)
    }

    /// `c` within the ranges of the lever; a year or strength of zero or below means the default.
    pub fn clamp(&self, c: Collapse) -> Collapse {
        let l = &self.lever;
        Collapse {
            onset_year: if c.onset_year > 0 {
                c.onset_year.min(l.year_last)
            } else {
                l.year_default
            },
            strength: if c.strength > 0.0 {
                c.strength.clamp(l.strength_min, l.strength_max)
            } else {
                l.strength_default
            },
        }
    }

    /// Share of the circulation lost in `year` (middle of the year).
    pub fn lost(&self, c: Collapse, year: i32) -> f64 {
        let x = (f64::from(year - c.onset_year) + 0.5) / self.decline_years.value;
        // A year before the onset has x < 0.
        let x = x.clamp(0.0, 1.0);
        c.strength * x * x * (3.0 - 2.0 * x)
    }

    /// Last year of the decline.
    pub fn end_year(&self, c: Collapse) -> i32 {
        c.onset_year + self.decline_years.value.ceil() as i32
    }

    /// The part of the loss `lost` that a day with the warming `dt_k` does not have yet.
    pub fn extra(&self, lost: f64, dt_k: f64) -> f64 {
        if lost <= 0.0 {
            return 0.0;
        }
        (lost - self.contained_per_k.value * dt_k.max(0.0)).max(0.0)
    }
}

// ----- pattern ------------------------------------------------------------------------------------

/// Quantities of the pattern table.
pub const QUANTITIES: [&str; 5] = [
    "temperature",
    "precipitation",
    "relative_humidity",
    "solar_radiation",
    "wind",
];

/// Change of the regional climate of every calendar month for the loss of the whole circulation:
/// temperature in K, the others as the natural logarithm of the ratio.
#[derive(Clone, Debug, PartialEq)]
pub struct AmocPattern {
    pub temperature_k: [f64; 12],
    pub precipitation: [f64; 12],
    pub relative_humidity: [f64; 12],
    pub solar_radiation: [f64; 12],
    pub wind: [f64; 12],
}

impl AmocPattern {
    /// Reads the table of [`Fitted::table`] (`quantity,month,mean,...`).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut values = [[f64::NAN; 12]; QUANTITIES.len()];
        for line in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .skip(1)
        {
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            let cell = QUANTITIES
                .iter()
                .position(|q| f.first() == Some(q))
                .zip(f.get(1).and_then(|m| m.parse::<usize>().ok()))
                .filter(|(_, m)| (1..=12).contains(m))
                .zip(f.get(2).and_then(|v| v.parse::<f64>().ok()));
            let Some(((q, m), v)) = cell else {
                return Err(format!("AMOC pattern: cannot read {line:?}"));
            };
            values[q][m - 1] = v;
        }
        if values.iter().flatten().any(|v| !v.is_finite()) {
            return Err("AMOC pattern: a month of a quantity is missing".into());
        }
        let [
            temperature_k,
            precipitation,
            relative_humidity,
            solar_radiation,
            wind,
        ] = values;
        Ok(Self {
            temperature_k,
            precipitation,
            relative_humidity,
            solar_radiation,
            wind,
        })
    }

    /// Changes the weather of one day in place: `values` holds `units x 6` numbers in forcing order of
    /// calendar `month` (1-12), `extra` is the share of the circulation lost beyond what the day
    /// carries ([`AmocRules::extra`]; negative takes a change back). `undercatch(unit)` gives the gauge factors of a
    /// unit. `extra == 0` leaves every bit as it is.
    pub fn perturb_day(
        &self,
        values: &mut [f32],
        month: u8,
        extra: f64,
        undercatch: impl Fn(usize) -> Option<Undercatch>,
    ) {
        if extra == 0.0 {
            return;
        }
        let m = usize::from(month - 1);
        let shift = self.temperature_k[m] * extra;
        let factor = |x: &[f64; 12]| (x[m] * extra).exp();
        let (rain, humidity) = (factor(&self.precipitation), factor(&self.relative_humidity));
        let (sun, wind) = (factor(&self.solar_radiation), factor(&self.wind));
        let es = |a: f64, b: f64| saturation_vapour_pressure(a) + saturation_vapour_pressure(b);
        for (u, w) in values.chunks_mut(VARS).enumerate() {
            let (low, high) = (f64::from(w[1]), f64::from(w[2]));
            let (low2, high2) = (low + shift, high + shift);
            let gauge =
                undercatch(u).map_or(1.0, |c| c.ratio(0.5 * (low + high), 0.5 * (low2 + high2)));
            w[0] = (f64::from(w[0]) * rain * gauge) as f32;
            w[1] = low2 as f32;
            w[2] = high2 as f32;
            w[3] = (f64::from(w[3]) * humidity * es(low2, high2) / es(low, high)) as f32;
            w[4] = (f64::from(w[4]) * sun) as f32;
            w[5] = (f64::from(w[5]) * wind) as f32;
        }
    }

    /// Mean change over the calendar months `months` (1-12) at the loss `extra`: temperature in K and
    /// the share of the precipitation, for the windows and messages.
    pub fn season(&self, months: &[u8], extra: f64) -> (f64, f64) {
        let mean = |f: &dyn Fn(usize) -> f64| {
            months.iter().map(|m| f(usize::from(m - 1))).sum::<f64>() / months.len().max(1) as f64
        };
        (
            mean(&|m| self.temperature_k[m] * extra),
            mean(&|m| (self.precipitation[m] * extra).exp() - 1.0),
        )
    }
}

// ----- fit ------------------------------------------------------------------------------------

/// Months of one model run: `(year, month, temperature, precipitation)` of the box.
pub type Months = Vec<(i32, u8, f64, f64)>;

/// A model with its control run and its run with a weakened circulation.
#[derive(Clone, Debug)]
pub struct ModelRuns {
    pub name: String,
    /// Models of one family count once.
    pub family: String,
    pub control: Months,
    pub hosing: Months,
    /// Strength of the circulation `(year, Sv)` of both runs.
    pub control_sv: Vec<(i32, f64)>,
    pub hosing_sv: Vec<(i32, f64)>,
}

/// What one model says.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelResponse {
    pub name: String,
    pub family: String,
    /// Mean strength of the control run, Sv, and the share lost in the hosing years.
    pub control_sv: f64,
    pub lost: f64,
    /// Change per calendar month as simulated: temperature (K), logarithm of the precipitation ratio.
    pub temperature_k: [f64; 12],
    pub precipitation: [f64; 12],
}

/// Response of one model; the strengths are the means over the years of its monthly data.
pub fn response(runs: &ModelRuns) -> Result<ModelResponse, String> {
    let strength = |months: &Months, sv: &[(i32, f64)]| -> Result<f64, String> {
        let first = months.iter().map(|r| r.0).min().unwrap_or(1);
        let last = months.iter().map(|r| r.0).max().unwrap_or(0);
        let v: Vec<f64> = sv
            .iter()
            .filter(|(y, _)| (first..=last).contains(y))
            .map(|(_, v)| *v)
            .collect();
        if v.is_empty() {
            return Err(format!("{}: no strength of the circulation", runs.name));
        }
        Ok(v.iter().sum::<f64>() / v.len() as f64)
    };
    let climate = |months: &Months| -> Result<[(f64, f64); 12], String> {
        let mut sum = [(0.0, 0.0, 0.0); 12];
        for &(_, m, t, p) in months {
            let s = &mut sum[usize::from(m - 1)];
            *s = (s.0 + t, s.1 + p, s.2 + 1.0);
        }
        if sum.iter().any(|s| s.2 < 1.0 || s.1 <= 0.0) {
            return Err(format!("{}: a calendar month has no data", runs.name));
        }
        Ok(sum.map(|s| (s.0 / s.2, s.1 / s.2)))
    };
    let (c_sv, h_sv) = (
        strength(&runs.control, &runs.control_sv)?,
        strength(&runs.hosing, &runs.hosing_sv)?,
    );
    let lost = 1.0 - h_sv / c_sv;
    if lost < 0.1 {
        return Err(format!("{}: the circulation did not weaken", runs.name));
    }
    let (c, h) = (climate(&runs.control)?, climate(&runs.hosing)?);
    Ok(ModelResponse {
        name: runs.name.clone(),
        family: runs.family.clone(),
        control_sv: c_sv,
        lost,
        temperature_k: std::array::from_fn(|m| h[m].0 - c[m].0),
        precipitation: std::array::from_fn(|m| (h[m].1 / c[m].1).ln()),
    })
}

/// A quantity per calendar month over the families.
#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    /// Mean of the families, smoothed.
    pub mean: [f64; 12],
    pub sd: [f64; 12],
    pub min: [f64; 12],
    pub max: [f64; 12],
}

/// The change of one half of the year in an equilibrium run, for quantities that only one model gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HalfYears {
    /// October to March and April to September, logarithm of the ratio for the whole circulation.
    pub winter: f64,
    pub summer: f64,
}

impl HalfYears {
    /// A cosine with its extremes at the turn and in the middle of the year whose means over the two
    /// halves are those given (the mean of a half wave is 2/pi of its height).
    pub fn months(self) -> [f64; 12] {
        let (mean, half) = (
            0.5 * (self.summer + self.winter),
            0.5 * (self.summer - self.winter),
        );
        // Mean of the six monthly values of a half wave: 1 / (6 sin(pi / 12)).
        let height = half * 6.0 * (std::f64::consts::PI / 12.0).sin();
        std::array::from_fn(|m| {
            // The half April to September is centred on the turn of June to July.
            let angle = std::f64::consts::TAU * (m as f64 - 5.5) / 12.0;
            mean + height * angle.cos()
        })
    }
}

/// The pattern with its spread.
#[derive(Clone, Debug)]
pub struct Fitted {
    pub families: usize,
    pub temperature_k: Spread,
    pub precipitation: Spread,
    pub relative_humidity: [f64; 12],
    pub solar_radiation: [f64; 12],
    pub wind: [f64; 12],
}

/// Mean and the first two harmonics of the year.
pub fn smooth_year(x: &[f64; 12]) -> [f64; 12] {
    let mean = x.iter().sum::<f64>() / 12.0;
    let mut out = [mean; 12];
    for k in 1..=2 {
        let angle = |m: usize| std::f64::consts::TAU * (k * m) as f64 / 12.0;
        let a = (0..12).map(|m| x[m] * angle(m).cos()).sum::<f64>() / 6.0;
        let b = (0..12).map(|m| x[m] * angle(m).sin()).sum::<f64>() / 6.0;
        for (m, o) in out.iter_mut().enumerate() {
            *o += a * angle(m).cos() + b * angle(m).sin();
        }
    }
    out
}

fn spread(members: &[[f64; 12]]) -> Spread {
    let n = members.len() as f64;
    let mean: [f64; 12] = std::array::from_fn(|m| members.iter().map(|x| x[m]).sum::<f64>() / n);
    let fold = |f: fn(f64, f64) -> f64, m: usize| {
        members.iter().map(|x| x[m]).reduce(f).unwrap_or(f64::NAN)
    };
    Spread {
        sd: std::array::from_fn(|m| {
            let ss: f64 = members.iter().map(|x| (x[m] - mean[m]).powi(2)).sum();
            (ss / (n - 1.0).max(1.0)).sqrt()
        }),
        min: std::array::from_fn(|m| fold(f64::min, m)),
        max: std::array::from_fn(|m| fold(f64::max, m)),
        mean: smooth_year(&mean),
    }
}

/// The pattern from the responses of the models; humidity, radiation and wind from the half years of
/// one model (`[relative humidity, solar radiation, wind]`).
pub fn fit(responses: &[ModelResponse], others: [HalfYears; 3]) -> Result<Fitted, String> {
    let mut families: Vec<&str> = responses.iter().map(|r| r.family.as_str()).collect();
    families.sort_unstable();
    families.dedup();
    if families.len() < 2 {
        return Err("a spread needs at least two families of models".into());
    }
    let per_family = |pick: fn(&ModelResponse) -> &[f64; 12]| -> Vec<[f64; 12]> {
        families
            .iter()
            .map(|f| {
                let of: Vec<&ModelResponse> = responses.iter().filter(|r| r.family == *f).collect();
                std::array::from_fn(|m| {
                    of.iter().map(|r| pick(r)[m] / r.lost).sum::<f64>() / of.len() as f64
                })
            })
            .collect()
    };
    let [relative_humidity, solar_radiation, wind] = others.map(HalfYears::months);
    Ok(Fitted {
        families: families.len(),
        temperature_k: spread(&per_family(|r| &r.temperature_k)),
        precipitation: spread(&per_family(|r| &r.precipitation)),
        relative_humidity,
        solar_radiation,
        wind,
    })
}

impl Fitted {
    /// The table [`AmocPattern::parse`] reads: `quantity,month,mean,sd,min,max,families`.
    pub fn table(&self) -> String {
        let mut out = String::from("quantity,month,mean,sd,min,max,families\n");
        for (q, s) in [
            (QUANTITIES[0], &self.temperature_k),
            (QUANTITIES[1], &self.precipitation),
        ] {
            for m in 0..12 {
                out += &format!(
                    "{q},{},{:.4},{:.4},{:.4},{:.4},{}\n",
                    m + 1,
                    s.mean[m],
                    s.sd[m],
                    s.min[m],
                    s.max[m],
                    self.families
                );
            }
        }
        for (q, v) in [
            (QUANTITIES[2], &self.relative_humidity),
            (QUANTITIES[3], &self.solar_radiation),
            (QUANTITIES[4], &self.wind),
        ] {
            for (m, x) in v.iter().enumerate() {
                out += &format!("{q},{},{x:.4},,,,1\n", m + 1);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> AmocRules {
        AmocRules::parse(include_str!("../../../regions/common/amoc.toml")).unwrap()
    }

    fn pattern() -> AmocPattern {
        AmocPattern {
            temperature_k: std::array::from_fn(|m| -3.0 - (m as f64 / 12.0)),
            precipitation: [-0.2; 12],
            relative_humidity: [-0.02; 12],
            solar_radiation: [0.04; 12],
            wind: [0.07; 12],
        }
    }

    const GAUGE: Undercatch = Undercatch {
        snow_correction: 1.47,
        rain_correction: 1.14,
        t_rain: 2.0,
        t_snow: -1.0,
    };

    fn day() -> Vec<f32> {
        vec![
            8.0, -1.0, 6.0, 0.6, 9.0, 2.0, //
            0.0, 12.0, 24.0, 1.5, 20.0, 1.0,
        ]
    }

    #[test]
    fn the_decline_begins_at_the_onset_and_ends_at_the_strength() {
        let r = rules();
        let c = Collapse {
            onset_year: 2030,
            strength: 0.8,
        };
        assert_eq!(r.lost(c, 2029), 0.0);
        assert_eq!(r.lost(c, 1950), 0.0);
        assert!(r.lost(c, 2030) > 0.0 && r.lost(c, 2030) < 0.01);
        let end = r.end_year(c);
        assert_eq!(r.lost(c, end), 0.8);
        assert_eq!(r.lost(c, end + 60), 0.8);
        let half = c.onset_year + (end - c.onset_year) / 2;
        assert!((r.lost(c, half) - 0.4).abs() < 0.02);
        assert!((2029..end).all(|y| r.lost(c, y + 1) >= r.lost(c, y)));
    }

    #[test]
    fn the_weakening_of_the_warming_patterns_is_not_counted_twice() {
        let r = rules();
        let c = r.contained_per_k.value;
        assert_eq!(r.extra(0.8, 0.0), 0.8);
        assert_eq!(r.extra(0.8, -1.0), 0.8, "cooling adds nothing");
        assert!((r.extra(0.8, 2.0) - (0.8 - 2.0 * c)).abs() < 1e-12);
        assert_eq!(
            r.extra(0.1, 4.0),
            0.0,
            "the patterns have lost more already"
        );
        assert_eq!(r.extra(0.0, -3.0), 0.0);
    }

    #[test]
    fn no_loss_changes_no_bit_and_steps_add_up() {
        let p = pattern();
        let mut same = day();
        p.perturb_day(&mut same, 1, 0.0, |_| Some(GAUGE));
        assert_eq!(same, day());
        let (mut once, mut twice) = (day(), day());
        p.perturb_day(&mut once, 1, 0.7, |_| Some(GAUGE));
        p.perturb_day(&mut twice, 1, 0.3, |_| Some(GAUGE));
        p.perturb_day(&mut twice, 1, 0.4, |_| Some(GAUGE));
        for (a, b) in once.iter().zip(&twice) {
            assert!((a - b).abs() <= 2e-6 * a.abs().max(1.0), "{a} {b}");
        }
        // And back again.
        p.perturb_day(&mut twice, 1, -0.7, |_| Some(GAUGE));
        for (a, b) in day().iter().zip(&twice) {
            assert!((a - b).abs() <= 3e-6 * a.abs().max(1.0), "{a} {b}");
        }
    }

    #[test]
    fn a_day_follows_the_pattern_and_keeps_its_true_precipitation() {
        let p = pattern();
        let mut d = day();
        p.perturb_day(&mut d, 1, 0.5, |_| Some(GAUGE));
        assert!((d[1] - (-2.5)).abs() < 1e-5 && (d[2] - 4.5).abs() < 1e-5);
        let true_before = 8.0 * GAUGE.factor(2.5);
        let true_after = f64::from(d[0]) * GAUGE.factor(1.0);
        assert!((true_after / true_before - (-0.1f64).exp()).abs() < 1e-6);
        // Relative humidity falls by 1 %, radiation rises by 2 %.
        let es = |a: f64, b: f64| saturation_vapour_pressure(a) + saturation_vapour_pressure(b);
        let rh = f64::from(d[3]) / es(-2.5, 4.5) / (0.6 / es(-1.0, 6.0));
        assert!((rh - (-0.01f64).exp()).abs() < 1e-6, "{rh}");
        assert!((f64::from(d[4]) / 9.0 - 0.02f64.exp()).abs() < 1e-6);
        assert_eq!(d[6], 0.0, "a dry day stays dry");
    }

    #[test]
    fn half_years_keep_their_means() {
        let h = HalfYears {
            winter: -0.01,
            summer: -0.05,
        };
        let m = h.months();
        let summer: f64 = m[3..9].iter().sum::<f64>() / 6.0;
        let winter: f64 = (m[..3].iter().sum::<f64>() + m[9..].iter().sum::<f64>()) / 6.0;
        assert!((summer - h.summer).abs() < 1e-12, "{summer}");
        assert!((winter - h.winter).abs() < 1e-12, "{winter}");
    }

    /// Two models that lost different shares of their circulation with the same response per
    /// share, a third of the same family as the second.
    #[test]
    fn the_fit_recovers_a_known_pattern() {
        let truth_t = |m: usize| -4.0 + 1.5 * (std::f64::consts::TAU * m as f64 / 12.0).cos();
        let truth_p = |m: usize| -0.2 + 0.1 * (std::f64::consts::TAU * m as f64 / 6.0).sin();
        let run = |name: &str, family: &str, lost: f64, sv: f64| {
            let months = |share: f64, years: std::ops::RangeInclusive<i32>| -> Months {
                years
                    .flat_map(|y| {
                        (1..=12u8).map(move |m| {
                            let k = usize::from(m - 1);
                            let wiggle = if y % 2 == 0 { 0.3 } else { -0.3 };
                            (
                                y,
                                m,
                                8.0 + wiggle + share * truth_t(k),
                                3.0 * (share * truth_p(k)).exp(),
                            )
                        })
                    })
                    .collect()
            };
            ModelRuns {
                name: name.into(),
                family: family.into(),
                control: months(0.0, 1..=100),
                hosing: months(lost, 51..=100),
                control_sv: (1..=100).map(|y| (y, sv)).collect(),
                hosing_sv: (1..=100)
                    .map(|y| (y, if y > 50 { sv * (1.0 - lost) } else { sv }))
                    .collect(),
            }
        };
        let responses: Vec<ModelResponse> = [
            run("a", "A", 0.4, 19.0),
            run("b1", "B", 0.7, 12.0),
            run("b2", "B", 0.5, 15.0),
        ]
        .iter()
        .map(|r| response(r).unwrap())
        .collect();
        assert!((responses[0].lost - 0.4).abs() < 1e-12);
        let flat = HalfYears {
            winter: 0.0,
            summer: 0.0,
        };
        let f = fit(&responses, [flat; 3]).unwrap();
        assert_eq!(f.families, 2);
        let p = AmocPattern::parse(&format!("# note\n{}", f.table())).unwrap();
        for m in 0..12 {
            assert!((p.temperature_k[m] - truth_t(m)).abs() < 1e-4);
            assert!((p.precipitation[m] - truth_p(m)).abs() < 1e-4);
            assert!(f.temperature_k.sd[m] < 1e-9);
        }
        let mut still = run("c", "C", 0.05, 17.0);
        still.name = "c".into();
        assert!(response(&still).is_err(), "no weakening, no pattern");
    }

    #[test]
    fn a_table_with_a_gap_is_refused() {
        assert!(AmocPattern::parse("quantity,month,mean\ntemperature,1,-3\n").is_err());
        assert!(AmocPattern::parse("quantity,month,mean\nbogus,1,-3\n").is_err());
    }
}
