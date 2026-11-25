// Daily-to-hourly rain cascade on the GPU (`upstream_sim::rain_cascade`, `SubdailyLayer::begin_day`):
// the same microcanonical cascade (8 + 16 hours, 8 + 8, then halves) with the same branching
// classes, the same SplitMix64 stream per seed, day and unit (64-bit integers as two u32 words), and
// the same Marsaglia-Tsang gamma draws for the Beta splits, in f32. The integer stream is exact;
// the uniforms carry 24 instead of 53 bits, so a draw that falls within 1e-7 of a class boundary
// may take the other branch than on the CPU (then that day's hours of that unit differ).
//
// Parameters (`cascade` buffer): the volume bounds `[level][season][3]` (30 values), then the
// branches `[level][season][position][volume]` with p10, p01, pxx, a, b (800 values).

@group(0) @binding(6) var<storage, read> cascade_p: array<f32>;
@group(0) @binding(7) var<storage, read_write> hours_state: array<f32>;

var<private> rng: vec2<u32>;

fn mul32(a: u32, b: u32) -> vec2<u32> {
    let a0 = a & 0xffffu;
    let a1 = a >> 16u;
    let b0 = b & 0xffffu;
    let b1 = b >> 16u;
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 16u) + (p01 & 0xffffu) + (p10 & 0xffffu);
    let lo = (p00 & 0xffffu) | (mid << 16u);
    let hi = p11 + (p01 >> 16u) + (p10 >> 16u) + (mid >> 16u);
    return vec2<u32>(lo, hi);
}

// Low 64 bits of a * b (x: low word, y: high word).
fn mul64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let p = mul32(a.x, b.x);
    return vec2<u32>(p.x, p.y + a.y * b.x + a.x * b.y);
}

fn add64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let lo = a.x + b.x;
    let carry = select(0u, 1u, lo < a.x);
    return vec2<u32>(lo, a.y + b.y + carry);
}

// a >> n for 0 < n < 32.
fn shr64(a: vec2<u32>, n: u32) -> vec2<u32> {
    return vec2<u32>((a.x >> n) | (a.y << (32u - n)), a.y >> n);
}

fn next_u64() -> vec2<u32> {
    rng = add64(rng, vec2<u32>(0x7F4A7C15u, 0x9E3779B9u));
    var z = rng;
    z = mul64(z ^ shr64(z, 30u), vec2<u32>(0x1CE4E5B9u, 0xBF58476Du));
    z = mul64(z ^ shr64(z, 27u), vec2<u32>(0x133111EBu, 0x94D049BBu));
    return z ^ shr64(z, 31u);
}

// Uniform in (0, 1) from the top 24 bits.
fn uniform01() -> f32 {
    let z = next_u64();
    return (f32(z.y >> 8u) + 0.5) / 16777216.0;
}

fn normal01() -> f32 {
    let u = uniform01();
    let v = uniform01();
    return sqrt(-2.0 * log(u)) * cos(6.283185307179586 * v);
}

// Gamma(shape, 1) after Marsaglia and Tsang (2000), as `rain_cascade::Rng::gamma` draws it.
fn gamma(shape_in: f32) -> f32 {
    var shape = shape_in;
    var boost = 1.0;
    if (shape < 1.0) {
        let u = uniform01();
        boost = pow(u, 1.0 / shape_in);
        shape = shape + 1.0;
    }
    let d = shape - 1.0 / 3.0;
    let c = 1.0 / sqrt(9.0 * d);
    for (var i = 0u; i < 1000u; i++) {
        let x = normal01();
        let w = 1.0 + c * x;
        let v = w * w * w;
        if (v <= 0.0) {
            continue;
        }
        let u = uniform01();
        // As on the CPU (`rain_cascade::Rng::gamma`), whose acceptance test has `- d ln v` where
        // Marsaglia and Tsang (2000) have `+ d ln v`; kept identical so that both paths draw the
        // same hours (see docs/modules/gpu.md, open points).
        if (log(u) < 0.5 * x * x + d - d * v - d * log(v)) {
            return d * v * boost;
        }
    }
    return d * boost;
}

fn beta01(a: f32, b: f32) -> f32 {
    let x = gamma(max(a, 0.05));
    let y = gamma(max(b, 0.05));
    if (x + y > 0.0) {
        return x / (x + y);
    }
    return 0.5;
}

// Draws the hours of lane `l` for the day's precipitation `p_in` into `shares` (as shares of the
// day) and its hours (mm) into the hours state; returns whether the day is wet.
fn draw_hours(l: u32, p_in: f32) -> bool {
    let hb = l * 24u;
    let total = max(p_in, 0.0);
    if (total <= 0.0) {
        for (var h = 0u; h < 24u; h++) {
            hours_state[hb + h] = 0.0;
        }
        return false;
    }
    let unit = u32(lp(l, L_UNIT));
    let dayc = vec2<u32>(gl.hours_day_lo, gl.hours_day_hi);
    let seed = vec2<u32>(gl.hours_seed_lo, gl.hours_seed_hi);
    rng = seed ^ mul64(dayc, vec2<u32>(0x7F4A7C15u, 0x9E3779B9u)) ^ mul64(vec2<u32>(unit, 0u), vec2<u32>(0xD192ED03u, 0xD1B54A32u));
    rng = rng ^ vec2<u32>(0x4F6CDD1Du, 0x2545F491u);
    let doy = gl.day_of_year;
    var s = 0u;
    if (doy >= 91u && doy <= 273u) {
        s = 1u;
    }
    var stage: array<f32, 24>;
    var lens: array<u32, 24>;
    var next: array<f32, 24>;
    var nlens: array<u32, 24>;
    stage[0] = total;
    lens[0] = 24u;
    var count = 1u;
    let parents = array<u32, 5>(24u, 16u, 8u, 4u, 2u);
    let firsts = array<u32, 5>(8u, 8u, 4u, 2u, 1u);
    for (var lv = 0u; lv < 5u; lv++) {
        let parent = parents[lv];
        var m = 0u;
        for (var k = 0u; k < count; k++) {
            let v = stage[k];
            let len = lens[k];
            if (len != parent) {
                next[m] = v;
                nlens[m] = len;
                m++;
                continue;
            }
            let first = firsts[lv];
            if (v <= 0.0) {
                next[m] = 0.0;
                nlens[m] = first;
                next[m + 1u] = 0.0;
                nlens[m + 1u] = parent - first;
                m += 2u;
                continue;
            }
            // Neighbours: adjacent boxes, or the last hours of the day before; the day after
            // counts as dry.
            var left = false;
            if (k > 0u) {
                left = stage[k - 1u] > 0.05;
            } else {
                var sum = 0.0;
                for (var h = 0u; h < len; h++) {
                    sum += hours_state[hb + 23u - h];
                }
                left = sum > 0.05;
            }
            var right = false;
            if (k + 1u < count) {
                right = stage[k + 1u] > 0.05;
            }
            var pos = 0u;
            if (!left && right) {
                pos = 1u;
            } else if (left && right) {
                pos = 2u;
            } else if (left && !right) {
                pos = 3u;
            }
            var vol = 0u;
            let bb = (lv * 2u + s) * 3u;
            for (var q = 0u; q < 3u; q++) {
                if (v > cascade_p[bb + q]) {
                    vol++;
                }
            }
            let br = 30u + (((lv * 2u + s) * 4u + pos) * 4u + vol) * 5u;
            let p10 = cascade_p[br];
            let p01 = cascade_p[br + 1u];
            let pxx = cascade_p[br + 2u];
            let u = uniform01() * max(p10 + p01 + pxx, 1e-12);
            var x = 0.0;
            if (u < p10) {
                x = 1.0;
            } else if (u < p10 + p01) {
                x = 0.0;
            } else {
                x = beta01(cascade_p[br + 3u], cascade_p[br + 4u]);
            }
            next[m] = v * x;
            nlens[m] = first;
            next[m + 1u] = v * (1.0 - x);
            nlens[m + 1u] = parent - first;
            m += 2u;
        }
        for (var k = 0u; k < m; k++) {
            stage[k] = next[k];
            lens[k] = nlens[k];
        }
        count = m;
    }
    for (var h = 0u; h < 24u; h++) {
        hours_state[hb + h] = stage[h];
        shares[h] = stage[h] / total;
    }
    return true;
}
