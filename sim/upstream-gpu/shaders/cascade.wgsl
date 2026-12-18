// Daily-to-hourly rain cascade on the GPU (`upstream_sim::rain_cascade`, `SubdailyLayer::begin_day`):
// the same microcanonical cascade (8 + 16 hours, 8 + 8, then halves) with the same branching
// classes, the same SplitMix64 stream per seed, day and unit (64-bit integers as two u32 words), and
// the same Marsaglia-Tsang gamma draws for the Beta splits, in f32. The integer stream is exact;
// the uniforms carry 24 instead of 53 bits, so a draw that falls within 1e-7 of a class boundary
// may take the other branch than on the CPU (then that day's hours of that unit differ).
//
// Parameters (`cascade` buffer): the volume bounds `[level][season][3]` (30 values), then the
// branches `[level][season][position][volume]` with p10, p01, pxx, a, b (800 values). With the
// storm field (`upstream_sim::storm_field`, flag at C_FIELD) the shift per hour and the weights of
// both seasons follow, then the normal quantiles (C_NORMAL_TABLE) and the quantile tables of the
// Beta splits (C_SPLIT_TABLE, `rain_cascade::SplitTables`).
//
// Storm field: one uniform number per box, Phi(sqrt(1 - n) G(x - v t, y) + sqrt(n) E), with the
// smooth field G of the level and day from nine hashed lattice nodes and the unit's own number E, the
// keys and lattice coordinates as 64-bit integers exactly as on the CPU (`storm_field.rs`); the
// number selects the branch and the Beta share through the split tables. The weights, the sum and
// Phi are f32, so a number within about 1e-6 of a branching boundary may take the other branch.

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

fn sub64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    return add64(a, add64(~b, vec2<u32>(1u, 0u)));
}

// Arithmetic a >> 16 of a signed 64-bit integer.
fn sar16(a: vec2<u32>) -> vec2<u32> {
    return vec2<u32>((a.x >> 16u) | (a.y << 16u), u32(i32(a.y) >> 16u));
}

// A signed 32-bit integer as 64 bits.
fn sext(v: u32) -> vec2<u32> {
    return vec2<u32>(v, select(0u, 0xffffffffu, (v & 0x80000000u) != 0u));
}

// SplitMix64 output function (`storm_field::mix`).
fn mix64(a: vec2<u32>) -> vec2<u32> {
    var z = mul64(a ^ shr64(a, 30u), vec2<u32>(0x1CE4E5B9u, 0xBF58476Du));
    z = mul64(z ^ shr64(z, 27u), vec2<u32>(0x133111EBu, 0x94D049BBu));
    return z ^ shr64(z, 31u);
}

const K_LEVEL = vec2<u32>(0x7F4A7C15u, 0x9E3779B9u);
const K_X = vec2<u32>(0xD192ED03u, 0xD1B54A32u);
const K_Y = vec2<u32>(0x2F3D8DD7u, 0x8CB92BA7u);
const K_UNIT = vec2<u32>(0x78BD642Fu, 0xA0761D64u);
const K_HOUR = vec2<u32>(0xA0B428DBu, 0xE7037ED1u);
const K_FIELD = vec2<u32>(0x1D5EED00u, 0x57072F1Eu);
const K_DAY = vec2<u32>(0x27D4EB4Fu, 0xC2B2AE3Du);

// Standard normal number from the top 24 bits of a hash (`storm_field::normal_of`).
fn normal_of(h: vec2<u32>) -> f32 {
    let u = h.y >> 8u;
    let k = u >> 14u;
    let f = f32(u & 0x3FFFu) / 16384.0;
    let a = cascade_p[C_NORMAL_TABLE + k];
    return a + f * (cascade_p[C_NORMAL_TABLE + k + 1u] - a);
}

// Standard normal distribution function, Abramowitz and Stegun (1964), 26.2.17.
fn normal_cdf(z: f32) -> f32 {
    let x = abs(z);
    let t = 1.0 / (1.0 + 0.2316419 * x);
    let poly = t * (0.319381530 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    let tail = exp(-0.5 * x * x) * 0.3989422804014327 * poly;
    return select(tail, 1.0 - tail, z >= 0.0);
}

// Quadratic B-spline weights of the nodes before, at and after the nearest node of a
// fixed-point coordinate (1/65536 of a cell); the nearest node in `node`.
var<private> node: vec2<u32>;
fn axis_weights(c: vec2<u32>) -> vec3<f32> {
    let s = add64(c, vec2<u32>(0x8000u, 0u));
    node = sar16(s);
    let g = f32(s.x & 0xFFFFu) / 65536.0 - 0.5;
    return vec3<f32>(0.5 * (0.5 - g) * (0.5 - g), 0.75 - g * g, 0.5 * (0.5 + g) * (0.5 + g));
}

// The storm field's uniform number of lane `l` (unit `unit`) for the box of `level` centred at
// hour `centre` of day `day` (the day count) in `season` (`storm_field::StormField::uniform`).
fn field_uniform(l: u32, unit: u32, season: u32, level: u32, day: vec2<u32>, centre: u32) -> f32 {
    let seed = vec2<u32>(gl.hours_seed_lo, gl.hours_seed_hi);
    let level_key = mix64(seed ^ K_FIELD ^ mul64(vec2<u32>(season * 8u + level + 1u, 0u), K_LEVEL));
    let key = mix64(level_key ^ mul64(day, K_DAY));
    let hour = vec2<u32>(centre, 0u);
    let pb = L_STORM + season * 4u;
    let px = (u32(i32(lp(l, pb))) << 16u) | u32(lp(l, pb + 1u));
    let py = (u32(i32(lp(l, pb + 2u))) << 16u) | u32(lp(l, pb + 3u));
    let shift = sext(u32(i32(cascade_p[C_FIELD + 1u + season])));
    let xi = sub64(sext(px), mul64(shift, hour));
    let wx = axis_weights(xi);
    let mx = node;
    let wy = axis_weights(sext(py));
    let my = node;
    var sum = 0.0;
    for (var b = 0u; b < 3u; b++) {
        let j = add64(my, sext(b - 1u));
        var row = 0.0;
        for (var a = 0u; a < 3u; a++) {
            let i = add64(mx, sext(a - 1u));
            let h = mix64(mix64(key ^ mul64(i, K_X)) ^ mul64(j, K_Y));
            row += wx[a] * normal_of(h);
        }
        sum += wy[b] * row;
    }
    let g = sum / sqrt(dot(wx, wx) * dot(wy, wy));
    let own = mix64(mix64(key ^ K_UNIT ^ mul64(vec2<u32>(unit, 0u), K_X)) ^ mul64(hour, K_HOUR));
    let wf = cascade_p[C_FIELD + 3u + season * 2u];
    let wn = cascade_p[C_FIELD + 4u + season * 2u];
    return clamp(normal_cdf(wf * g + wn * normal_of(own)), 0.0, 1.0);
}

// Share of the first child for the uniform number `u` (`rain_cascade::SplitTables::split`).
fn field_split(cls: u32, br: u32, u: f32) -> f32 {
    let p10 = cascade_p[br];
    let p01 = cascade_p[br + 1u];
    let pxx = cascade_p[br + 2u];
    let w = u * max(p10 + p01 + pxx, 1e-12);
    if (w < p01) {
        return 0.0;
    }
    if (w >= p01 + pxx) {
        return 1.0;
    }
    let pos = clamp((w - p01) / pxx, 0.0, 1.0) * f32(C_SPLIT_STEPS);
    let k = min(u32(pos), C_SPLIT_STEPS - 1u);
    let f = pos - f32(k);
    let q = C_SPLIT_TABLE + cls * (C_SPLIT_STEPS + 1u);
    return cascade_p[q + k] + f * (cascade_p[q + k + 1u] - cascade_p[q + k]);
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
        // Acceptance test of Marsaglia and Tsang (2000), as on the CPU (`rain_cascade::Rng::gamma`).
        if (log(u) < 0.5 * x * x + d - d * v + d * log(v)) {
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
    let dayc = cur_hours_day;
    let seed = vec2<u32>(gl.hours_seed_lo, gl.hours_seed_hi);
    rng = seed ^ mul64(dayc, vec2<u32>(0x7F4A7C15u, 0x9E3779B9u)) ^ mul64(vec2<u32>(unit, 0u), vec2<u32>(0xD192ED03u, 0xD1B54A32u));
    rng = rng ^ vec2<u32>(0x4F6CDD1Du, 0x2545F491u);
    let doy = cur_doy;
    var s = 0u;
    if (doy >= 91u && doy <= 273u) {
        s = 1u;
    }
    let field = lp(l, L_STORM_ON) > 0.5 && cascade_p[C_FIELD] > 0.5;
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
        var start = 0u;
        for (var k = 0u; k < count; k++) {
            let v = stage[k];
            let len = lens[k];
            let centre = start + len / 2u;
            start += len;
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
            let cls = ((lv * 2u + s) * 4u + pos) * 4u + vol;
            let br = 30u + cls * 5u;
            let p10 = cascade_p[br];
            let p01 = cascade_p[br + 1u];
            let pxx = cascade_p[br + 2u];
            var x = 0.0;
            if (field) {
                x = field_split(cls, br, field_uniform(l, unit, s, lv, dayc, centre));
            } else {
                let u = uniform01() * max(p10 + p01 + pxx, 1e-12);
                if (u < p10) {
                    x = 1.0;
                } else if (u < p10 + p01) {
                    x = 0.0;
                } else {
                    x = beta01(cascade_p[br + 3u], cascade_p[br + 4u]);
                }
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
