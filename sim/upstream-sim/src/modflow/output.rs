//! Readers of the MODFLOW 6 binary output (double precision, little endian).
//!
//! Head file (`model.hds`), one record per layer, time step and saved period:
//!
//! | bytes | type | field |
//! |---|---|---|
//! | 4 | int32 | `kstp`, time step of the stress period |
//! | 4 | int32 | `kper`, stress period |
//! | 8 | float64 | `pertim`, time in the stress period |
//! | 8 | float64 | `totim`, total time |
//! | 16 | char | text, `HEAD` padded with blanks |
//! | 4+4+4 | int32 | `ncol`, `nrow`, `ilay` |
//! | 8 x ncol x nrow | float64 | heads, row by row from the north; inactive cells and dry
//! | | | cells carry 1e30 |
//!
//! Cell-by-cell budget file (`model.cbc`), the "compact" budget form MODFLOW 6 always writes:
//!
//! | bytes | type | field |
//! |---|---|---|
//! | 4+4 | int32 | `kstp`, `kper` |
//! | 16 | char | budget term, e.g. `STO-SY`, `RIV`, `DRN`, `WEL`, `RCHA` |
//! | 4+4+4 | int32 | `ncol`, `nrow`, `-nlay` (negative marks the compact form) |
//! | 4 | int32 | `imeth`: 1 = full array, 6 = list |
//! | 8+8+8 | float64 | `delt`, `pertim`, `totim` |
//!
//! `imeth` 1 continues with ncol x nrow x nlay float64 flows (m3/day, positive into the
//! cell). `imeth` 6 continues with four 16-character names (model and package of the two
//! ends of every flow), `ndat` (int32, 1 + number of auxiliary variables), the auxiliary
//! names (16 characters each), `nlist` (int32) and `nlist` records of `node1` (int32),
//! `node2` (int32), the flow `q` (float64, positive into the model cell `node1`) and the
//! auxiliary values (float64). Boundary packages list the model cell as `node1`; `node2`
//! is the position within the package list.

use std::path::Path;

/// Value written for inactive and dry cells.
pub const NO_HEAD: f64 = 1.0e30;

/// Heads of one saved time step.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadRecord {
    pub kstp: i32,
    pub kper: i32,
    pub totim_days: f64,
    /// One value per grid cell, row by row; [`NO_HEAD`] where inactive or dry.
    pub heads: Vec<f64>,
}

/// One budget record.
#[derive(Clone, Debug, PartialEq)]
pub struct BudgetRecord {
    pub kstp: i32,
    pub kper: i32,
    pub term: String,
    pub delt_days: f64,
    pub totim_days: f64,
    pub data: BudgetData,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BudgetData {
    /// Flow of every cell, m3/day.
    Array(Vec<f64>),
    /// (cell number counted from 1, flow m3/day) of every list entry; the cell number is the
    /// flattened `row * ncol + col + 1` of the model cell.
    List(Vec<(usize, f64)>),
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at + n;
        let s = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| format!("binary file ends early at byte {}", self.at))?;
        self.at = end;
        Ok(s)
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn text(&mut self, n: usize) -> Result<String, String> {
        Ok(String::from_utf8_lossy(self.take(n)?).trim().to_string())
    }
    fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }
}

/// Reads all head records of a grid with `ncol` columns and `nrow` rows (one layer).
pub fn read_heads(path: &Path, ncol: usize, nrow: usize) -> Result<Vec<HeadRecord>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut cur = Cursor {
        bytes: &bytes,
        at: 0,
    };
    let mut out = Vec::new();
    while !cur.done() {
        let kstp = cur.i32()?;
        let kper = cur.i32()?;
        let _pertim = cur.f64()?;
        let totim = cur.f64()?;
        let text = cur.text(16)?;
        let (c, r, _layer) = (cur.i32()?, cur.i32()?, cur.i32()?);
        if text != "HEAD" || c as usize != ncol || r as usize != nrow {
            return Err(format!(
                "head file does not match the grid: {text} {c} x {r}, expected {ncol} x {nrow}"
            ));
        }
        let raw = cur.take(8 * ncol * nrow)?;
        let heads = raw
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| f64::from_le_bytes(*b))
            .collect();
        out.push(HeadRecord {
            kstp,
            kper,
            totim_days: totim,
            heads,
        });
    }
    Ok(out)
}

/// Reads all budget records of the cell-by-cell budget file.
pub fn read_budget(path: &Path) -> Result<Vec<BudgetRecord>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut cur = Cursor {
        bytes: &bytes,
        at: 0,
    };
    let mut out = Vec::new();
    while !cur.done() {
        let kstp = cur.i32()?;
        let kper = cur.i32()?;
        let term = cur.text(16)?;
        let (ncol, nrow, nlay) = (cur.i32()?, cur.i32()?, cur.i32()?);
        if nlay >= 0 {
            return Err("budget file is not in the compact form".into());
        }
        let imeth = cur.i32()?;
        let delt = cur.f64()?;
        let _pertim = cur.f64()?;
        let totim = cur.f64()?;
        let data = match imeth {
            1 => {
                let count = (ncol as usize) * (nrow as usize) * (-nlay) as usize;
                let raw = cur.take(8 * count)?;
                BudgetData::Array(
                    raw.as_chunks::<8>()
                        .0
                        .iter()
                        .map(|b| f64::from_le_bytes(*b))
                        .collect(),
                )
            }
            6 => {
                for _ in 0..4 {
                    cur.text(16)?;
                }
                let ndat = cur.i32()?;
                for _ in 1..ndat {
                    cur.text(16)?;
                }
                let nlist = cur.i32()? as usize;
                let mut list = Vec::with_capacity(nlist);
                for _ in 0..nlist {
                    let node1 = cur.i32()? as usize;
                    let _node2 = cur.i32()?;
                    let q = cur.f64()?;
                    for _ in 1..ndat {
                        cur.f64()?;
                    }
                    list.push((node1, q));
                }
                BudgetData::List(list)
            }
            other => return Err(format!("budget record {term}: unsupported imeth {other}")),
        };
        out.push(BudgetRecord {
            kstp,
            kper,
            term,
            delt_days: delt,
            totim_days: totim,
            data,
        });
    }
    Ok(out)
}

/// Percent discrepancy of the volumetric budget of the last time step in a listing file
/// (`PERCENT DISCREPANCY =`), as MODFLOW prints it; the largest absolute value over all steps.
pub fn max_budget_discrepancy_percent(listing: &Path) -> Result<f64, String> {
    let text =
        std::fs::read_to_string(listing).map_err(|e| format!("{}: {e}", listing.display()))?;
    let mut worst = 0.0f64;
    for line in text.lines() {
        if let Some(rest) = line.split("PERCENT DISCREPANCY =").nth(1)
            && let Ok(v) = rest.trim().parse::<f64>()
        {
            worst = worst.max(v.abs());
        }
    }
    Ok(worst)
}
