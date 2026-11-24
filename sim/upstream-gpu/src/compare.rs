//! Comparison of two fitted parameter sets against the tolerance of the GPU fit.
//!
//! The GPU pair stages work in f32 (`docs/research/gpu-compute.md`), so a fit with them is not
//! bit-identical to the CPU fit. Tolerance, from the measurements on Greimpersdorf and country
//! cut-outs (largest differences found: 1.6e-6 and 1.3e-4):
//!
//! - correlation matrices `p_corr`, `amount_corr`, `other_ceps`: absolute 1e-5;
//! - `alpha`, `beta`, `amount_coupling` (found by simulation from the correlations): absolute 1e-3;
//! - every other parameter: identical.

use std::io::{BufRead, BufReader, Read};

use upstream_sim::weather::params::WeatherParams;

/// Fields that the GPU pair stages compute directly.
pub const CORRELATION_FIELDS: [&str; 3] = ["p_corr", "amount_corr", "other_ceps"];
/// Absolute tolerance of [`CORRELATION_FIELDS`].
pub const CORRELATION_TOLERANCE: f64 = 1e-5;
/// Fields calibrated by simulation from the correlations.
pub const CALIBRATED_FIELDS: [&str; 3] = ["alpha", "beta", "amount_coupling"];
/// Absolute tolerance of [`CALIBRATED_FIELDS`].
pub const CALIBRATED_TOLERANCE: f64 = 1e-3;

/// Tolerance of a field (0 = must be identical).
pub fn tolerance(field: &str) -> f64 {
    if CORRELATION_FIELDS.contains(&field) {
        CORRELATION_TOLERANCE
    } else if CALIBRATED_FIELDS.contains(&field) {
        CALIBRATED_TOLERANCE
    } else {
        0.0
    }
}

/// Difference of one field.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDiff {
    pub name: String,
    pub values: usize,
    /// Number of values that differ at all.
    pub differ: usize,
    pub max_abs: f64,
    pub mean_abs: f64,
}

impl FieldDiff {
    pub fn within_tolerance(&self) -> bool {
        self.max_abs <= tolerance(&self.name)
    }
}

#[derive(Default)]
struct Acc {
    values: usize,
    differ: usize,
    max_abs: f64,
    sum_abs: f64,
}

impl Acc {
    fn add(&mut self, a: f64, b: f64) {
        self.values += 1;
        // NaN in both counts as equal.
        if a.to_bits() != b.to_bits() && !(a.is_nan() && b.is_nan()) {
            self.differ += 1;
            let d = (a - b).abs();
            let d = if d.is_nan() { f64::INFINITY } else { d };
            self.max_abs = self.max_abs.max(d);
            self.sum_abs += d;
        }
    }

    fn finish(self, name: &str) -> FieldDiff {
        FieldDiff {
            name: name.to_string(),
            values: self.values,
            differ: self.differ,
            max_abs: self.max_abs,
            mean_abs: self.sum_abs / self.values.max(1) as f64,
        }
    }
}

/// Field-by-field differences of two parameter sets (same number of units).
pub fn compare_params(a: &WeatherParams, b: &WeatherParams) -> Result<Vec<FieldDiff>, String> {
    let (fa, fb) = (a.fields(), b.fields());
    let mut out = Vec::with_capacity(fa.len());
    for ((name, x), (name_b, y)) in fa.iter().zip(&fb) {
        if name != name_b || x.len() != y.len() {
            return Err(format!("field {name} does not match {name_b}"));
        }
        let mut acc = Acc::default();
        for (&p, &q) in x.iter().zip(y.iter()) {
            acc.add(p, q);
        }
        out.push(acc.finish(name));
    }
    Ok(out)
}

/// Whitespace-separated tokens of a stream, read through a buffer (the parameter text of a
/// country is several gigabytes, with single lines of gigabytes).
struct Tokens<R: Read> {
    reader: BufReader<R>,
    token: Vec<u8>,
}

impl<R: Read> Tokens<R> {
    fn new(r: R) -> Self {
        Self {
            reader: BufReader::with_capacity(1 << 20, r),
            token: Vec::with_capacity(32),
        }
    }

    fn next_token(&mut self) -> Result<Option<&str>, String> {
        self.token.clear();
        loop {
            let buf = self.reader.fill_buf().map_err(|e| e.to_string())?;
            if buf.is_empty() {
                break;
            }
            let mut used = 0;
            let mut done = false;
            for &c in buf {
                used += 1;
                if c.is_ascii_whitespace() {
                    if !self.token.is_empty() {
                        done = true;
                        break;
                    }
                } else {
                    self.token.push(c);
                }
            }
            self.reader.consume(used);
            if done {
                break;
            }
        }
        if self.token.is_empty() {
            return Ok(None);
        }
        std::str::from_utf8(&self.token)
            .map(Some)
            .map_err(|e| e.to_string())
    }

    fn number(&mut self) -> Result<f64, String> {
        let t = self.next_token()?.ok_or("unexpected end of file")?;
        t.parse::<f64>().map_err(|_| format!("bad number {t:?}"))
    }
}

/// Field-by-field differences of two `params.txt` files (single precision text), streamed.
pub fn compare_text<A: Read, B: Read>(a: A, b: B) -> Result<Vec<FieldDiff>, String> {
    let (mut ta, mut tb) = (Tokens::new(a), Tokens::new(b));
    for t in [
        &mut ta.next_token()?.map(str::to_string),
        &mut tb.next_token()?.map(str::to_string),
    ] {
        if t.as_deref() != Some("upstream-weather-params") {
            return Err("not a weather parameter file".into());
        }
    }
    ta.number()?;
    tb.number()?;
    let mut out = Vec::new();
    while let Some(name) = ta.next_token()?.map(str::to_string) {
        let other = tb.next_token()?.map(str::to_string);
        if other.as_deref() != Some(name.as_str()) {
            return Err(format!("field {name} does not match {other:?}"));
        }
        let (na, nb) = (ta.number()?, tb.number()?);
        if na != nb {
            return Err(format!("field {name}: {na} against {nb} values"));
        }
        let mut acc = Acc::default();
        for _ in 0..na as usize {
            acc.add(ta.number()?, tb.number()?);
        }
        out.push(acc.finish(&name));
    }
    Ok(out)
}

/// Table of the differences (fields that differ, or all with `all`) and whether every field is
/// within its tolerance.
pub fn report(diffs: &[FieldDiff], all: bool) -> (String, bool) {
    let mut text = String::from(
        "| field | values | differ | max abs diff | mean abs diff | tolerance |\n|---|---:|---:|---:|---:|---|\n",
    );
    let mut ok = true;
    for d in diffs {
        let within = d.within_tolerance();
        ok &= within;
        if all || d.differ > 0 || !within {
            text += &format!(
                "| {} | {} | {} | {:.3e} | {:.3e} | {:e}{} |\n",
                d.name,
                d.values,
                d.differ,
                d.max_abs,
                d.mean_abs,
                tolerance(&d.name),
                if within { "" } else { " EXCEEDED" }
            );
        }
    }
    (text, ok)
}
