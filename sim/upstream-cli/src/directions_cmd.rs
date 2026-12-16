//! `upstream-cli directions <grid_prefix> --out <file>`: the D8 direction codes of a terrain grid
//! (`upstream_sim::terrain`, one byte per cell), as the catchment `network` step routes them.
//! `country network` writes the same file as `d8.bin` beside its units; a catchment has none.

use crate::{Options, RawGrid};
use upstream_sim::terrain;

pub fn run(prefix: &str, options: &Options) -> Result<(), String> {
    let out = options.0.get("out").ok_or("--out is required")?;
    let dem = RawGrid::read(prefix)?.f32_grid()?;
    let dirs = terrain::flow_directions(&terrain::fill_depressions(&dem));
    std::fs::write(out, &dirs.data).map_err(|e| format!("{out}: {e}"))
}
