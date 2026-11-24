// Tetrachoric correlation of every pair (i < j) in single precision: the correlation rho of a
// standard bivariate normal pair with P(X <= t_i, Y <= t_j) = joint[i][j] / days.
//
// Same algorithm as `upstream_sim::weather::numeric::tetrachoric`: bisection on rho in
// [-0.9999, 0.9999] (40 steps) of the bivariate normal probability by Plackett's identity with
// the substitution s = sin(theta) (Drezner and Wesolowsky 1990, Journal of Statistical
// Computation and Simulation 35, 101-107) and Gauss-Legendre quadrature; normal CDF after
// Hart (1968) in the form of West (2005, Wilmott Magazine 9, 54-56). One thread per pair, no
// shared state, so the result is deterministic on a given device and driver.
//
// exp, sin, cos and asin are evaluated here with polynomials (only +, *, / and ldexp), because
// the precision of the built-in functions is implementation-defined in Vulkan (for sin and cos
// an absolute error up to 2^-11) and differed between vendors by up to 2e-4 in rho.

struct Params {
    series: u32,
    nodes: u32,
    days: f32,
    _pad: u32,
}

@group(0) @binding(0) var<uniform> prm: Params;
@group(0) @binding(1) var<storage, read> t: array<f32>;
@group(0) @binding(2) var<storage, read> joint: array<u32>;
// Gauss-Legendre nodes and weights on [-1, 1].
@group(0) @binding(3) var<storage, read> rule: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read_write> r: array<f32>;

const TAU: f32 = 6.283185307179586;

const LN2_HI: f32 = 0.693145751953125;
const LN2_LO: f32 = 1.428606765330187e-6;
const HALF_PI: f32 = 1.5707963267948966;

// e^x for x <= 0: x = k ln 2 + r with |r| <= ln 2 / 2, Taylor polynomial of degree 8 in r
// (truncation below 1e-9 relative), scaled by 2^k.
fn exp_neg(x: f32) -> f32 {
    if (x < -103.0) {
        return 0.0;
    }
    let k = round(x * 1.4426950408889634);
    let r = (x - k * LN2_HI) - k * LN2_LO;
    var p = 1.0 / 40320.0;
    p = p * r + 1.0 / 5040.0;
    p = p * r + 1.0 / 720.0;
    p = p * r + 1.0 / 120.0;
    p = p * r + 1.0 / 24.0;
    p = p * r + 1.0 / 6.0;
    p = p * r + 0.5;
    p = p * r + 1.0;
    p = p * r + 1.0;
    return ldexp(p, i32(k));
}

// sin and cos on [-pi/2, pi/2] by their Taylor series to x^13 and x^14 (truncation below 1e-9).
fn sin_small(x: f32) -> f32 {
    let z = x * x;
    var p = -1.0 / 6227020800.0;
    p = p * z + 1.0 / 39916800.0;
    p = p * z - 1.0 / 362880.0;
    p = p * z + 1.0 / 5040.0;
    p = p * z - 1.0 / 120.0;
    p = p * z + 1.0 / 6.0;
    return x - x * z * p;
}

fn cos_small(x: f32) -> f32 {
    let z = x * x;
    var p = -1.0 / 87178291200.0;
    p = p * z + 1.0 / 479001600.0;
    p = p * z - 1.0 / 3628800.0;
    p = p * z + 1.0 / 40320.0;
    p = p * z - 1.0 / 720.0;
    p = p * z + 1.0 / 24.0;
    p = p * z - 0.5;
    return 1.0 + z * p;
}

// asin after the single-precision Cephes asinf (Moshier 1989, Methods and Programs for
// Mathematical Functions): polynomial in x^2 up to 0.5, half-angle reduction above.
fn asin_poly(x: f32) -> f32 {
    let a = abs(x);
    var z: f32;
    var s: f32;
    var big = false;
    if (a > 0.5) {
        z = 0.5 * (1.0 - a);
        s = sqrt(z);
        big = true;
    } else {
        z = a * a;
        s = a;
    }
    var p = 4.2163199048e-2;
    p = p * z + 2.4181311049e-2;
    p = p * z + 4.5470025998e-2;
    p = p * z + 7.4953002686e-2;
    p = p * z + 1.6666752422e-1;
    var r = s + s * z * p;
    if (big) {
        r = HALF_PI - 2.0 * r;
    }
    return select(r, -r, x < 0.0);
}

fn norm_cdf(x: f32) -> f32 {
    let xa = abs(x);
    if (xa > 37.0) {
        return select(0.0, 1.0, x > 0.0);
    }
    let e = exp_neg(-0.5 * xa * xa);
    var tail: f32;
    if (xa < 7.07106781186547) {
        var b = 3.52624965998911e-2 * xa + 0.700383064443688;
        b = b * xa + 6.37396220353165;
        b = b * xa + 33.912866078383;
        b = b * xa + 112.079291497871;
        b = b * xa + 221.213596169931;
        b = b * xa + 220.206867912376;
        var c = 8.83883476483184e-2 * xa + 1.75566716318264;
        c = c * xa + 16.064177579207;
        c = c * xa + 86.7807322029461;
        c = c * xa + 296.564248779674;
        c = c * xa + 637.333633378831;
        c = c * xa + 793.826512519948;
        c = c * xa + 440.413735824752;
        tail = e * b / c;
    } else {
        var b = xa + 0.65;
        b = xa + 4.0 / b;
        b = xa + 3.0 / b;
        b = xa + 2.0 / b;
        b = xa + 1.0 / b;
        tail = e / b / 2.506628274631;
    }
    return select(tail, 1.0 - tail, x > 0.0);
}

fn bivariate(h: f32, k: f32, rho: f32, base: f32) -> f32 {
    if (rho == 0.0) {
        return base;
    }
    let upper = asin_poly(clamp(rho, -0.999999, 0.999999));
    let half = 0.5 * upper;
    var sum = 0.0;
    for (var n = 0u; n < prm.nodes; n++) {
        let node = rule[n];
        let theta = half + half * node.x;
        let s = sin_small(theta);
        let c = cos_small(theta);
        let q = h * h - 2.0 * s * h * k + k * k;
        sum += node.y * exp_neg(-q / (2.0 * c * c));
    }
    return base + sum * half / TAU;
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.y;
    let j = gid.x;
    let s = prm.series;
    if (i >= s || j >= s || j <= i) {
        return;
    }
    let h = t[i];
    let k = t[j];
    let p = f32(joint[i * s + j]) / prm.days;
    let base = norm_cdf(h) * norm_cdf(k);
    var lo = -0.9999;
    var hi = 0.9999;
    var rho: f32;
    if (bivariate(h, k, hi, base) - p <= 0.0) {
        rho = hi;
    } else if (bivariate(h, k, lo, base) - p >= 0.0) {
        rho = lo;
    } else {
        for (var it = 0u; it < 40u; it++) {
            let mid = 0.5 * (lo + hi);
            if (bivariate(h, k, mid, base) - p < 0.0) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        rho = 0.5 * (lo + hi);
    }
    r[i * s + j] = rho;
}
