// C[i][j] = sum_w popcount(B[w][i] & B[w][j]) for a band of output rows i in [row0, row0 + rows).
//
// B holds the flags of `series` series bit-packed along the days: `series x words` u32, row-major
// (the 64-bit rows of `upstream_sim::weather::pairs::pack_flags` read as pairs of u32, low word
// first; days past the end are zero bits). Integer
// arithmetic, so the counts are exact and independent of scheduling. Same 64 x 64 block layout
// as gemm_tn.wgsl; blocks strictly below the diagonal are skipped (the host mirrors them).

struct Dims {
    words: u32,
    series: u32,
    row0: u32,
    rows: u32,
}

@group(0) @binding(0) var<uniform> dims: Dims;
@group(0) @binding(1) var<storage, read> bits: array<u32>;
@group(0) @binding(2) var<storage, read_write> out: array<u32>;

const TB: u32 = 64u;
const TK: u32 = 16u;

var<workgroup> xs: array<array<u32, 64>, 16>;
var<workgroup> ys: array<array<u32, 64>, 16>;

@compute @workgroup_size(16, 16, 1)
fn main(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let bi = dims.row0 + wg.y * TB;
    let bj = wg.x * TB;
    if (bj + TB <= bi) {
        return;
    }
    let tx = lid.x;
    let ty = lid.y;
    let flat = ty * 16u + tx;

    var acc: array<array<u32, 4>, 4>;
    for (var a = 0u; a < 4u; a++) {
        for (var b = 0u; b < 4u; b++) {
            acc[a][b] = 0u;
        }
    }
    for (var w0 = 0u; w0 < dims.words; w0 += TK) {
        for (var l = 0u; l < 4u; l++) {
            let e = flat + l * 256u;
            let kk = e % TK;
            let col = e / TK;
            let w = w0 + kk;
            let gi = bi + col;
            let gj = bj + col;
            var xv = 0u;
            var yv = 0u;
            if (w < dims.words && gi < dims.series) {
                xv = bits[gi * dims.words + w];
            }
            if (w < dims.words && gj < dims.series) {
                yv = bits[gj * dims.words + w];
            }
            xs[kk][col] = xv;
            ys[kk][col] = yv;
        }
        workgroupBarrier();
        for (var kk = 0u; kk < TK; kk++) {
            var xr: array<u32, 4>;
            var yr: array<u32, 4>;
            for (var a = 0u; a < 4u; a++) {
                xr[a] = xs[kk][ty * 4u + a];
                yr[a] = ys[kk][tx * 4u + a];
            }
            for (var a = 0u; a < 4u; a++) {
                for (var b = 0u; b < 4u; b++) {
                    acc[a][b] += countOneBits(xr[a] & yr[b]);
                }
            }
        }
        workgroupBarrier();
    }
    for (var a = 0u; a < 4u; a++) {
        let gi = bi + ty * 4u + a;
        if (gi >= dims.row0 + dims.rows || gi >= dims.series) {
            continue;
        }
        for (var b = 0u; b < 4u; b++) {
            let gj = bj + tx * 4u + b;
            if (gj < dims.series) {
                out[(gi - dims.row0) * dims.series + gj] = acc[a][b];
            }
        }
    }
}
