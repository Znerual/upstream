//! Compact binary form of a trained generator (`generator.bin`): what [`Generator`] uses, not
//! the correlation matrices it was derived from.
//!
//! Layout (little endian, format version 1):
//!
//! ```text
//! header   b"UPWTHGEN" | version u32 | kind u32 (1 = generator) | units u32 | sections u32
//! section  name length u16 | name (UTF-8) | type u8 (1 = f64, 2 = f32, 3 = u32) | count u64 | values
//! trailer  b"CHECKSUM" | FNV-1a 64 of every byte before the trailer
//! ```
//!
//! Sections:
//!
//! - `param:<name>`: every field of [`WeatherParams::fields`] except the correlation matrices
//!   ([`MATRIX_FIELDS`]); f64 up to [`F64_MAX_VALUES`] values, f32 above (the quantile tables;
//!   the text form keeps single precision for every field).
//! - per field `p` (occurrence), `a` (amount), `eps` (residual of the other variables) and month
//!   `m`: either `chol:<field>:<m>`, the lower Cholesky factor as its packed lower triangle
//!   (row by row, `n (n + 1) / 2` values), or `lr_w:<field>:<m>` (`n x k`, row-major) and
//!   `lr_d:<field>:<m>` (`n`), the low-rank form of [`FieldFactor::LowRank`], or `sp_i:<field>:<m>`
//!   (u32, `n x m` neighbour indices), `sp_b:<field>:<m>` (`n x m` weights) and `sp_d:<field>:<m>`
//!   (`n`), the nearest-neighbour form of [`FieldFactor::Sparse`]. Factors are f64 when
//!   all of them together have at most [`F64_MAX_VALUES`] values, else f32.
//!
//! Symmetric matrices are never stored (only factors, triangles of them); the checksum detects a
//! truncated or damaged file.

use std::collections::BTreeMap;
use std::io::{self, Write};

use super::factor::FieldFactor;
use super::generator::Generator;
use super::params::{MATRIX_FIELDS, WeatherParams};

/// File magic.
pub const MAGIC: &[u8; 8] = b"UPWTHGEN";
/// Format version.
pub const VERSION: u32 = 1;
const KIND_GENERATOR: u32 = 1;
const TRAILER: &[u8; 8] = b"CHECKSUM";
/// Fields and factor sets up to this many values are stored in f64, larger ones in f32.
pub const F64_MAX_VALUES: usize = 1 << 22;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
    h
}

/// Whether `bytes` start like a compact generator file.
pub fn is_generator_file(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && &bytes[..8] == MAGIC
}

/// A writer that hashes and counts everything it writes.
struct Hashing<W: Write> {
    inner: W,
    hash: u64,
    bytes: u64,
}

impl<W: Write> Hashing<W> {
    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        self.hash = fnv(self.hash, b);
        self.bytes += b.len() as u64;
        self.inner.write_all(b)
    }

    fn section(&mut self, name: &str, values: &[f64], f32_values: bool) -> io::Result<()> {
        let name_bytes = name.as_bytes();
        self.put(&(name_bytes.len() as u16).to_le_bytes())?;
        self.put(name_bytes)?;
        self.put(&[if f32_values { 2 } else { 1 }])?;
        self.put(&(values.len() as u64).to_le_bytes())?;
        let mut buf = Vec::with_capacity(8 * 4096);
        for chunk in values.chunks(4096) {
            buf.clear();
            for &v in chunk {
                if f32_values {
                    buf.extend_from_slice(&(v as f32).to_le_bytes());
                } else {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
            }
            self.put(&buf)?;
        }
        Ok(())
    }
}

impl<W: Write> Hashing<W> {
    fn section_u32(&mut self, name: &str, values: &[u32]) -> io::Result<()> {
        let name_bytes = name.as_bytes();
        self.put(&(name_bytes.len() as u16).to_le_bytes())?;
        self.put(name_bytes)?;
        self.put(&[3])?;
        self.put(&(values.len() as u64).to_le_bytes())?;
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.put(&bytes)
    }
}

const FIELDS: [&str; 3] = ["p", "a", "eps"];

/// Writes the compact form of `generator` and returns the number of bytes written.
pub fn write_generator(generator: &Generator, out: impl Write) -> io::Result<u64> {
    let params = &generator.params;
    let (l_p, l_a, l_eps) = generator.factors();
    let all = [l_p, l_a, l_eps];
    let factor_values: usize = all
        .iter()
        .flat_map(|f| f.iter())
        .map(|f| match f {
            FieldFactor::Cholesky { n, .. } => n * (n + 1) / 2,
            FieldFactor::LowRank { n, k, .. } => n * k + n,
            FieldFactor::Sparse { n, m, .. } => n * m + n,
        })
        .sum();
    let factors_f32 = factor_values > F64_MAX_VALUES;
    let fields: Vec<_> = params
        .fields()
        .into_iter()
        .filter(|(name, _)| !MATRIX_FIELDS.contains(name))
        .collect();
    let sections = fields.len()
        + all
            .iter()
            .flat_map(|f| f.iter())
            .map(|f| match f {
                FieldFactor::Cholesky { .. } => 1,
                FieldFactor::LowRank { .. } => 2,
                FieldFactor::Sparse { .. } => 3,
            })
            .sum::<usize>();
    let mut w = Hashing {
        inner: out,
        hash: FNV_OFFSET,
        bytes: 0,
    };
    w.put(MAGIC)?;
    w.put(&VERSION.to_le_bytes())?;
    w.put(&KIND_GENERATOR.to_le_bytes())?;
    w.put(&(params.units as u32).to_le_bytes())?;
    w.put(&(sections as u32).to_le_bytes())?;
    for (name, values) in &fields {
        w.section(
            &format!("param:{name}"),
            values,
            values.len() > F64_MAX_VALUES,
        )?;
    }
    for (field, factors) in FIELDS.iter().zip(all) {
        for (m, f) in factors.iter().enumerate() {
            match f {
                FieldFactor::Cholesky { n, l } => {
                    let packed: Vec<f64> = (0..*n)
                        .flat_map(|i| l[i * n..i * n + i + 1].iter().copied())
                        .collect();
                    w.section(&format!("chol:{field}:{m}"), &packed, factors_f32)?;
                }
                FieldFactor::LowRank { w: wm, d, .. } => {
                    w.section(&format!("lr_w:{field}:{m}"), wm, factors_f32)?;
                    w.section(&format!("lr_d:{field}:{m}"), d, factors_f32)?;
                }
                FieldFactor::Sparse { idx, b, d, .. } => {
                    w.section_u32(&format!("sp_i:{field}:{m}"), idx)?;
                    w.section(&format!("sp_b:{field}:{m}"), b, factors_f32)?;
                    w.section(&format!("sp_d:{field}:{m}"), d, factors_f32)?;
                }
            }
        }
    }
    let hash = w.hash;
    w.inner.write_all(TRAILER)?;
    w.inner.write_all(&hash.to_le_bytes())?;
    w.inner.flush()?;
    Ok(w.bytes + 16)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&e| e <= self.bytes.len())
            .ok_or("generator file is truncated")?;
        let s = &self.bytes[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

/// Reads a compact generator file (the whole file in memory) and builds the generator.
pub fn read_generator(bytes: &[u8]) -> Result<Generator, String> {
    if !is_generator_file(bytes) {
        return Err("not a compact weather generator file".into());
    }
    if bytes.len() < 8 + 16 + 16 {
        return Err("generator file is truncated".into());
    }
    let body = &bytes[..bytes.len() - 16];
    let trailer = &bytes[bytes.len() - 16..];
    if &trailer[..8] != TRAILER {
        return Err("generator file is truncated (no checksum)".into());
    }
    let stored = u64::from_le_bytes(trailer[8..].try_into().unwrap());
    if fnv(FNV_OFFSET, body) != stored {
        return Err("generator file is damaged (checksum mismatch)".into());
    }
    let mut r = Reader { bytes: body, at: 8 };
    let version = r.u32()?;
    if version != VERSION {
        return Err(format!(
            "generator file format {version}, this build reads {VERSION}"
        ));
    }
    if r.u32()? != KIND_GENERATOR {
        return Err("not a generator file".into());
    }
    let units = r.u32()? as usize;
    let sections = r.u32()? as usize;
    let mut map: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut indices: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for _ in 0..sections {
        let len = u16::from_le_bytes(r.take(2)?.try_into().unwrap()) as usize;
        let name = std::str::from_utf8(r.take(len)?)
            .map_err(|_| "bad section name")?
            .to_string();
        let kind = r.take(1)?[0];
        let count = u64::from_le_bytes(r.take(8)?.try_into().unwrap()) as usize;
        if kind == 3 {
            let v = r
                .take(count.checked_mul(4).ok_or("bad section size")?)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect();
            indices.insert(name, v);
            continue;
        }
        let values: Vec<f64> = match kind {
            1 => r
                .take(count.checked_mul(8).ok_or("bad section size")?)?
                .as_chunks::<8>()
                .0
                .iter()
                .map(|b| f64::from_le_bytes(*b))
                .collect(),
            2 => r
                .take(count.checked_mul(4).ok_or("bad section size")?)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f64::from(f32::from_le_bytes(*b)))
                .collect(),
            other => return Err(format!("section {name}: unknown value type {other}")),
        };
        map.insert(name, values);
    }
    if r.at != body.len() {
        return Err("generator file has trailing data".into());
    }
    let mut params_map = BTreeMap::new();
    let mut take = |key: &str| map.remove(key);
    let names: Vec<&str> = WeatherParams::zeros(0)
        .fields()
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    for name in names {
        if let Some(v) = take(&format!("param:{name}")) {
            params_map.insert(name.to_string(), v);
        }
    }
    let params = WeatherParams::from_fields(&params_map, true)?;
    if params.units != units {
        return Err("generator file: units in header and parameters differ".into());
    }
    if MATRIX_FIELDS.iter().any(|f| params_map.contains_key(*f)) {
        return Err("generator file must not hold the correlation matrices".into());
    }
    let mut factors: Vec<Vec<FieldFactor>> = Vec::new();
    for (field, n) in FIELDS.iter().zip([units, units, 5 * units]) {
        let mut months = Vec::with_capacity(12);
        for m in 0..12 {
            if let Some(packed) = take(&format!("chol:{field}:{m}")) {
                if packed.len() != n * (n + 1) / 2 {
                    return Err(format!("chol:{field}:{m}: wrong size"));
                }
                let mut l = vec![0.0; n * n];
                let mut at = 0;
                for i in 0..n {
                    l[i * n..i * n + i + 1].copy_from_slice(&packed[at..at + i + 1]);
                    at += i + 1;
                }
                months.push(FieldFactor::Cholesky { n, l });
            } else if let Some(idx) = indices.remove(&format!("sp_i:{field}:{m}")) {
                let b = take(&format!("sp_b:{field}:{m}"))
                    .ok_or(format!("generator file: sp_b:{field}:{m} missing"))?;
                let d = take(&format!("sp_d:{field}:{m}"))
                    .ok_or(format!("generator file: sp_d:{field}:{m} missing"))?;
                let width = idx.len() / n.max(1);
                if d.len() != n || b.len() != idx.len() || idx.len() != n * width {
                    return Err(format!("sp:{field}:{m}: wrong size"));
                }
                for i in 0..n {
                    for c in 0..width {
                        if idx[i * width + c] as usize >= i.max(1) && b[i * width + c] != 0.0 {
                            return Err(format!("sp_i:{field}:{m}: neighbour not before element"));
                        }
                    }
                }
                months.push(FieldFactor::Sparse {
                    n,
                    m: width,
                    idx,
                    b,
                    d,
                });
            } else {
                let w = take(&format!("lr_w:{field}:{m}"))
                    .ok_or(format!("generator file: no factor for {field}, month {m}"))?;
                let d = take(&format!("lr_d:{field}:{m}"))
                    .ok_or(format!("generator file: lr_d:{field}:{m} missing"))?;
                if d.len() != n || w.len() % n.max(1) != 0 {
                    return Err(format!("lr:{field}:{m}: wrong size"));
                }
                months.push(FieldFactor::LowRank {
                    n,
                    k: w.len() / n.max(1),
                    w,
                    d,
                });
            }
        }
        factors.push(months);
    }
    if let Some(extra) = map.keys().chain(indices.keys()).next() {
        return Err(format!("generator file: unknown section {extra}"));
    }
    let l_eps = factors.pop().unwrap();
    let l_a = factors.pop().unwrap();
    let l_p = factors.pop().unwrap();
    Generator::from_factors(params, l_p, l_a, l_eps)
}

/// A generator from either form: the compact binary file or the text parameters
/// (`params.txt`, from which the factors are computed).
pub fn load_generator(bytes: &[u8]) -> Result<Generator, String> {
    if is_generator_file(bytes) {
        read_generator(bytes)
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| "weather parameters: not text")?;
        let mut g = Generator::new(WeatherParams::from_text(text)?);
        g.drop_matrices();
        Ok(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::calendar::days_from_civil;
    use crate::weather::generator::GenerateOptions;
    use crate::weather::tests::small_params;

    fn generated(g: &Generator) -> Vec<f32> {
        let start = days_from_civil(2030, 1, 1);
        let mut rng = crate::calibrate::Rng::new(3);
        let mut state = g.stationary_state(start, &mut rng);
        g.generate_until(&mut state, start + 400, 5, 1, &GenerateOptions::default())
            .values
    }

    #[test]
    fn the_compact_form_reproduces_the_generator() {
        let p = small_params(6);
        let g = Generator::new(p);
        let mut bytes = Vec::new();
        let written = write_generator(&g, &mut bytes).unwrap();
        assert_eq!(written as usize, bytes.len());
        let h = read_generator(&bytes).unwrap();
        // Small regions keep f64 factors: the same weather bit for bit.
        assert_eq!(generated(&g), generated(&h));
        // Writing the read generator gives the same file.
        let mut again = Vec::new();
        write_generator(&h, &mut again).unwrap();
        assert_eq!(bytes, again);
    }

    #[test]
    fn damage_and_truncation_are_detected() {
        let g = Generator::new(small_params(4));
        let mut bytes = Vec::new();
        write_generator(&g, &mut bytes).unwrap();
        let mut damaged = bytes.clone();
        let mid = damaged.len() / 2;
        damaged[mid] ^= 1;
        assert!(read_generator(&damaged).unwrap_err().contains("checksum"));
        assert!(read_generator(&bytes[..bytes.len() - 20]).is_err());
        assert!(read_generator(b"upstream-weather-params 1\n").is_err());
    }

    #[test]
    fn the_sparse_form_round_trips() {
        let mut g = Generator::new(small_params(8));
        g.drop_matrices();
        g.compact_residual_sparse(6);
        let mut bytes = Vec::new();
        write_generator(&g, &mut bytes).unwrap();
        let h = read_generator(&bytes).unwrap();
        assert_eq!(h.factors().2[0].describe(), "6 neighbours of 40");
        assert_eq!(generated(&g), generated(&h));
    }

    #[test]
    fn the_low_rank_form_round_trips() {
        let mut g = Generator::new(small_params(8));
        g.drop_matrices();
        let shares = g.compact_residual(5, 7);
        assert!(shares.iter().all(|&s| s > 0.0 && s <= 1.0 + 1e-9));
        let mut bytes = Vec::new();
        write_generator(&g, &mut bytes).unwrap();
        let h = read_generator(&bytes).unwrap();
        assert_eq!(h.factors().2[0].extra_deviates(), 5);
        assert_eq!(generated(&g), generated(&h));
    }
}
