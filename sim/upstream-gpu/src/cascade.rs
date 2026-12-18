//! Parameters of the rain cascade (`upstream_sim::rain_cascade::CascadeParams`) as the GPU
//! shader reads them (`shaders/cascade.wgsl`).

use upstream_sim::rain_cascade::{
    CLASSES, CascadeParams, LEVELS, SPLIT_STEPS, SplitTables, VOLUMES,
};
use upstream_sim::storm_field::{NORMAL_STEPS, normal_table};

/// Offset of the storm field in the flat parameters: a flag (1 with the field), the eastward
/// shift per hour of both seasons (1/65536 of a cell, f32-exact integers), the weights
/// `sqrt(1 - n)` and `sqrt(n)` of both seasons; then the normal quantiles and the split tables.
pub const FIELD: usize = 830;
/// Offset of the table of normal quantiles (`storm_field::normal_table`).
pub const NORMAL_TABLE: usize = 840;
/// Offset of the quantile tables of the Beta splits (`rain_cascade::SplitTables`).
pub const SPLIT_TABLE: usize = NORMAL_TABLE + NORMAL_STEPS + 1;

/// Volume bounds `[level][season][3]`, then the branches `[level][season][position][volume]`
/// as p10, p01, pxx, a, b; with the storm field ([`FIELD`]) its parameters and tables.
pub fn flatten(c: &CascadeParams) -> Vec<f32> {
    assert_eq!(c.branch.len(), LEVELS.len(), "cascade levels");
    assert_eq!(VOLUMES, 4, "the shader assumes four volume classes");
    let mut v = Vec::with_capacity(SPLIT_TABLE + CLASSES * (SPLIT_STEPS + 1));
    for level in &c.bounds_mm {
        for season in level {
            v.extend(season.iter().map(|&x| x as f32));
        }
    }
    for level in &c.branch {
        for season in level {
            for position in season {
                for b in position {
                    v.extend([b.p10, b.p01, b.pxx, b.a, b.b].map(|x| x as f32));
                }
            }
        }
    }
    debug_assert_eq!(v.len(), FIELD);
    let Some(f) = &c.storm else {
        // The flag 0: no field.
        v.extend([0.0; NORMAL_TABLE - FIELD]);
        return v;
    };
    let (w0, n0) = f.weights(0);
    let (w1, n1) = f.weights(1);
    let shift = [f.shift(0), f.shift(1)];
    assert!(
        shift.iter().all(|s| s.abs() < 1 << 24),
        "the storm field's shift must be f32-exact"
    );
    v.extend([
        1.0,
        shift[0] as f32,
        shift[1] as f32,
        w0 as f32,
        n0 as f32,
        w1 as f32,
        n1 as f32,
        0.0,
        0.0,
        0.0,
    ]);
    v.extend(normal_table().iter().map(|&x| x as f32));
    v.extend(SplitTables::new(c).quantiles.iter().map(|&x| x as f32));
    v
}

/// WGSL constants of the flat cascade parameters, prepended to the shaders.
pub fn constants() -> String {
    [
        ("C_FIELD", FIELD),
        ("C_NORMAL_TABLE", NORMAL_TABLE),
        ("C_SPLIT_TABLE", SPLIT_TABLE),
        ("C_SPLIT_STEPS", SPLIT_STEPS),
    ]
    .iter()
    .map(|(n, v)| format!("const {n}: u32 = {v}u;\n"))
    .collect()
}
