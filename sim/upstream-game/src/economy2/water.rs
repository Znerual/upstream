//! Water per unit of industrial output: trends of the record by branch and country, their test out of sample, and the fading trend of
//! the game (`docs/modules/economy.md`, section 6a).

use std::collections::BTreeMap;

use super::csv::Csv;
use super::estimate::{least_squares, quantile};
use super::rules::WaterRules;

/// Logarithm of the water per real value added by country and year.
pub type Branch = BTreeMap<String, BTreeMap<i32, f64>>;

/// `industry_water.csv` by branch.
pub fn parse(text: &str) -> Result<BTreeMap<String, Branch>, String> {
    let t = Csv::parse("industry_water.csv", text)?;
    let (c, b, y, w, v) = (
        t.column("country")?,
        t.column("branch")?,
        t.numbers("year")?,
        t.numbers("water")?,
        t.numbers("value")?,
    );
    let mut out: BTreeMap<String, Branch> = BTreeMap::new();
    for r in 0..t.len() {
        out.entry(t.text(r, b).into())
            .or_default()
            .entry(t.text(r, c).into())
            .or_default()
            .insert(y[r] as i32, (w[r] / v[r]).ln());
    }
    Ok(out)
}

/// Percent a year of every country with at least `least` years in `years`.
pub fn trends(branch: &Branch, countries: &[&str], years: (i32, i32), least: usize) -> Vec<f64> {
    countries
        .iter()
        .filter_map(|c| {
            let points: Vec<_> = branch.get(*c)?.range(years.0..=years.1).collect();
            if points.len() < least {
                return None;
            }
            let x: Vec<Vec<f64>> = points
                .iter()
                .map(|p| vec![1.0, f64::from(*p.0 - years.0)])
                .collect();
            let y: Vec<f64> = points.iter().map(|p| *p.1).collect();
            least_squares(&x, &y).map(|b| 100.0 * b[1])
        })
        .collect()
}

/// Median of the countries and their spread (1.48 x median distance from it, the standard deviation of a normal distribution).
pub fn middle(v: &[f64]) -> (f64, f64) {
    let median = |v: &[f64]| {
        let mut s = v.to_vec();
        s.sort_by(f64::total_cmp);
        quantile(&s, 0.5)
    };
    let m = median(v);
    let away: Vec<f64> = v.iter().map(|x| (x - m).abs()).collect();
    (m, 1.4826 * median(&away))
}

/// Median absolute error of the logarithm of the intensity after `origin`, for a trend of `percent` a year from the mean of the last
/// three years.
pub fn error_after(branch: &Branch, countries: &[&str], origin: i32, percent: f64) -> (f64, usize) {
    let mut errors = Vec::new();
    for c in countries {
        let Some(d) = branch.get(*c) else { continue };
        let last: Vec<_> = d.range(..=origin).rev().take(3).collect();
        if last.len() < 3 {
            continue;
        }
        let year = last.iter().map(|p| f64::from(*p.0)).sum::<f64>() / 3.0;
        let level = last.iter().map(|p| *p.1).sum::<f64>() / 3.0;
        errors.extend(
            d.range(origin + 1..)
                .map(|(y, x)| (x - level - percent / 100.0 * (f64::from(*y) - year)).abs()),
        );
    }
    let n = errors.len();
    errors.sort_by(f64::total_cmp);
    (
        if n == 0 {
            f64::NAN
        } else {
            quantile(&errors, 0.5)
        },
        n,
    )
}

/// Water per output of a product after `years` against the start. The measured trend fades to the trend of the long run; `luck` is the
/// place of the campaign in the spread of the countries (standard normal).
pub fn intensity(rules: &WaterRules, product: &str, years: f64, luck: f64) -> f64 {
    let first = rules
        .trend
        .value
        .get(product)
        .copied()
        .unwrap_or(rules.trend_others.get())
        + luck * rules.trend_spread.get();
    let last = rules.long_run_trend.get();
    let fade = std::f64::consts::LN_2 / rules.half_life_years.get();
    ((last * years + (first - last) * (1.0 - (-fade * years).exp()) / fade) / 100.0).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy2::Economy2;

    #[test]
    fn trends_and_errors_of_a_small_panel() {
        let mut t = String::from("country,branch,year,water,value\n");
        for (c, k) in [("AA", 0.03), ("BB", 0.05), ("CC", 0.04)] {
            for y in 2000..2020 {
                t += &format!(
                    "{c},C,{y},{},100\n",
                    50.0 * f64::exp(-k * f64::from(y - 2000))
                );
            }
        }
        let all = parse(&t).expect("panel");
        let d = &all["C"];
        let v = trends(d, &["AA", "BB", "CC", "ZZ"], (2000, 2019), 8);
        let (m, s) = middle(&v);
        assert!(v.len() == 3 && (m + 4.0).abs() < 1e-6 && (s - 1.4826).abs() < 1e-6);
        assert!(error_after(d, &["CC"], 2010, -4.0).0 < 1e-9);
        assert!(error_after(d, &["CC"], 2010, 0.0).0 > 0.1);
    }

    #[test]
    fn the_trend_starts_as_measured_and_fades() {
        let read = |p: &str| {
            std::fs::read_to_string(format!("{}/../../regions/{p}", env!("CARGO_MANIFEST_DIR")))
                .expect("rules")
        };
        let e = Economy2::parse(
            &read("common/economy2.toml"),
            &read("austria/economy2.toml"),
        )
        .expect("rules")
        .expect("rules");
        let w = &e.rules.water;
        let rate = |y: f64, luck: f64| {
            100.0 * (intensity(w, "C17", y + 0.01, luck) / intensity(w, "C17", y, luck)).ln() / 0.01
        };
        assert_eq!(intensity(w, "C17", 0.0, 1.0), 1.0);
        assert!((rate(0.0, 0.0) - w.trend.value["C17"]).abs() < 0.01);
        assert!((rate(0.0, 1.0) - rate(0.0, 0.0) - w.trend_spread.get()).abs() < 0.01);
        assert!((rate(200.0, 0.0) - w.long_run_trend.get()).abs() < 0.01);
        assert!(intensity(w, "C28", 50.0, 0.0) > intensity(w, "C17", 50.0, 0.0));
    }
}
