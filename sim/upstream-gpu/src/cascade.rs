//! Parameters of the rain cascade (`upstream_sim::rain_cascade::CascadeParams`) as the GPU
//! shader reads them (`shaders/cascade.wgsl`).

use upstream_sim::rain_cascade::{CascadeParams, LEVELS, VOLUMES};

/// Volume bounds `[level][season][3]`, then the branches `[level][season][position][volume]`
/// as p10, p01, pxx, a, b.
pub fn flatten(c: &CascadeParams) -> Vec<f32> {
    assert_eq!(c.branch.len(), LEVELS.len(), "cascade levels");
    assert_eq!(VOLUMES, 4, "the shader assumes four volume classes");
    let mut v = Vec::with_capacity(30 + 800);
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
    v
}
