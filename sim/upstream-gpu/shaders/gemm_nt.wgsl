// C[i][j] = sum_d X[i][d] * Y[j][d] for a band of output rows i in [row0, row0 + rows).
//
// X is `p x days`, Y is `q x days` (one row per series, as `upstream_sim::weather::pairs`), f32. Every output element is accumulated by
// exactly one thread in ascending day order, so the result does not depend on scheduling
// (deterministic run to run; no atomics). Work per workgroup: a 64 x 64 output block, 4 x 4
// per thread, days streamed through workgroup memory in chunks of 16.
//
// Precision: with KAHAN, each chunk of 16 products is summed in f32 and the chunk sums are
// added with Kahan compensation (Kahan 1965, CACM 8, 40). The output holds the f32 sum `s` and
// the compensation `c`; the host forms `s - c` in f64. Without KAHAN, `c` is zero.
//
// With SYMMETRIC, blocks strictly below the diagonal are skipped; the host mirrors them.

override KAHAN: bool = true;
override SYMMETRIC: bool = false;

struct Dims {
    days: u32,
    p: u32,
    q: u32,
    row0: u32,
    rows: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

@group(0) @binding(0) var<uniform> dims: Dims;
@group(0) @binding(1) var<storage, read> x: array<f32>;
@group(0) @binding(2) var<storage, read> y: array<f32>;
// Output band: `rows x q` pairs (s, c).
@group(0) @binding(3) var<storage, read_write> out: array<vec2<f32>>;

const TB: u32 = 64u;
const TK: u32 = 16u;

var<workgroup> xs: array<array<f32, 64>, 16>;
var<workgroup> ys: array<array<f32, 64>, 16>;

@compute @workgroup_size(16, 16, 1)
fn main(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let bi = dims.row0 + wg.y * TB;     // first output row of the block (global index)
    let bj = wg.x * TB;                 // first output column of the block
    // Uniform per workgroup, so the early return keeps barriers uniform.
    if (SYMMETRIC && bj + TB <= bi) {
        return;
    }
    let tx = lid.x;
    let ty = lid.y;
    let flat = ty * 16u + tx;

    var s: array<array<f32, 4>, 4>;
    var c: array<array<f32, 4>, 4>;
    for (var a = 0u; a < 4u; a++) {
        for (var b = 0u; b < 4u; b++) {
            s[a][b] = 0.0;
            c[a][b] = 0.0;
        }
    }

    for (var d0 = 0u; d0 < dims.days; d0 += TK) {
        // Load a 16 x 64 slice of X and of Y (4 values per thread each); neighbouring threads
        // read neighbouring days of one series.
        for (var l = 0u; l < 4u; l++) {
            let e = flat + l * 256u;
            let kk = e % TK;
            let col = e / TK;
            let d = d0 + kk;
            let gi = bi + col;
            let gj = bj + col;
            var xv = 0.0;
            var yv = 0.0;
            if (d < dims.days && gi < dims.p) {
                xv = x[gi * dims.days + d];
            }
            if (d < dims.days && gj < dims.q) {
                yv = y[gj * dims.days + d];
            }
            xs[kk][col] = xv;
            ys[kk][col] = yv;
        }
        workgroupBarrier();
        var part: array<array<f32, 4>, 4>;
        for (var a = 0u; a < 4u; a++) {
            for (var b = 0u; b < 4u; b++) {
                part[a][b] = 0.0;
            }
        }
        for (var kk = 0u; kk < TK; kk++) {
            var xr: array<f32, 4>;
            var yr: array<f32, 4>;
            for (var a = 0u; a < 4u; a++) {
                xr[a] = xs[kk][ty * 4u + a];
                yr[a] = ys[kk][tx * 4u + a];
            }
            for (var a = 0u; a < 4u; a++) {
                for (var b = 0u; b < 4u; b++) {
                    part[a][b] = part[a][b] + xr[a] * yr[b];
                }
            }
        }
        for (var a = 0u; a < 4u; a++) {
            for (var b = 0u; b < 4u; b++) {
                if (KAHAN) {
                    let yk = part[a][b] - c[a][b];
                    let t = s[a][b] + yk;
                    c[a][b] = (t - s[a][b]) - yk;
                    s[a][b] = t;
                } else {
                    s[a][b] = s[a][b] + part[a][b];
                }
            }
        }
        workgroupBarrier();
    }

    for (var a = 0u; a < 4u; a++) {
        let gi = bi + ty * 4u + a;
        if (gi >= dims.row0 + dims.rows || gi >= dims.p) {
            continue;
        }
        for (var b = 0u; b < 4u; b++) {
            let gj = bj + tx * 4u + b;
            if (gj < dims.q) {
                out[(gi - dims.row0) * dims.q + gj] = vec2<f32>(s[a][b], c[a][b]);
            }
        }
    }
}
