// Land phase of a basin day for a batch of lanes (`upstream_sim::land_batch`), one thread per
// lane (one unit of one basin or ensemble member) looping over its tiles in class order. A
// line-by-line port of the CPU land phase in f32:
//
// - `landcover::tile::step_with_sealed` (degree-day snow with the class melt scale, frost index,
//   soakaways of the disconnected impervious share, interception, crop coefficient and CO2
//   factor, impervious runoff),
// - `land::soil_and_response` with the single-store soil or `soil::step` (layered soil: cascade,
//   infiltration excess daily or from hourly rain shares, wetness, compensated root uptake),
// - `LandCover::step_unit` (share-weighted sums over the tiles) and `LandCover::aggregate`,
//   `LandCover::sync_to_column` (on lanes marked for synchronisation).
//
// Derived constants (capacities, root share, compaction factor, drained fractions) are computed on
// the host in f64. The index constants (L_*, T_*, G_*, O_*, MODE_*, LANE_COUNT, TILE_COUNT) are
// prepended by the host from `upstream_sim::land_batch`.

struct Globals {
    lanes: u32,
    day_of_year: u32,
    tiles: u32,
    flags: u32,
    hours_day_lo: u32,
    hours_day_hi: u32,
    hours_seed_lo: u32,
    hours_seed_hi: u32,
    // Days of the block (inputs and outputs day after day) and lanes that return their hours.
    days: u32,
    slots: u32,
    pad0: u32,
    pad1: u32,
    g: array<vec4<f32>, 2>,
}

@group(0) @binding(0) var<uniform> gl: Globals;
@group(0) @binding(1) var<storage, read> lane_p: array<f32>;
@group(0) @binding(2) var<storage, read> tile_p: array<f32>;
@group(0) @binding(3) var<storage, read_write> tile_s: array<f32>;
@group(0) @binding(4) var<storage, read> day: array<f32>;
@group(0) @binding(5) var<storage, read_write> outb: array<f32>;

const TAU: f32 = 6.283185307179586;

var<private> shares: array<f32, 24>;
// Day of the year and hour-cascade day counter of the day being stepped.
var<private> cur_doy: u32;
var<private> cur_hours_day: vec2<u32>;

struct St {
    snow: f32,
    soil: f32,
    subsoil: f32,
    upper: f32,
    lower: f32,
    frost: f32,
}

struct Fx {
    rain: f32,
    snowfall: f32,
    melt: f32,
    et: f32,
    recharge: f32,
    percolation: f32,
    fast: f32,
    interflow: f32,
    baseflow: f32,
    sealed: f32,
    surface: f32,
    excess: f32,
}

fn gv(i: u32) -> f32 {
    return gl.g[i / 4u][i % 4u];
}

fn lp(l: u32, i: u32) -> f32 {
    return lane_p[l * LANE_COUNT + i];
}

fn tp(t: u32, i: u32) -> f32 {
    return tile_p[t * TILE_COUNT + i];
}

fn load_state(t: u32) -> St {
    let b = t * 6u;
    return St(tile_s[b], tile_s[b + 1u], tile_s[b + 2u], tile_s[b + 3u], tile_s[b + 4u], tile_s[b + 5u]);
}

fn store_state(t: u32, s: St) {
    let b = t * 6u;
    tile_s[b] = s.snow;
    tile_s[b + 1u] = s.soil;
    tile_s[b + 2u] = s.subsoil;
    tile_s[b + 3u] = s.upper;
    tile_s[b + 4u] = s.lower;
    tile_s[b + 5u] = s.frost;
}

// x^y with the CPU's conventions at x = 0 (0^0 = 1, 0^y = 0 for y > 0); x >= 0.
fn powf(x: f32, y: f32) -> f32 {
    if (x <= 0.0) {
        return select(0.0, 1.0, y == 0.0);
    }
    if (x == 1.0) {
        return 1.0;
    }
    return pow(x, y);
}

// `FrostParams::advance`.
fn frost_advance(l: u32, index: f32, temperature: f32, swe: f32) -> f32 {
    let depth_cm = max(swe, 0.0) / lp(l, L_FROST_DENSITY) * 100.0;
    let k = select(lp(l, L_FROST_K_WARM), lp(l, L_FROST_K_COLD), temperature < 0.0);
    return max(lp(l, L_FROST_DECAY) * index - temperature * exp(-0.4 * k * depth_cm), 0.0);
}

// `FrostParams::frozen_fraction` (0 without the frost routine).
fn frozen_fraction(l: u32, index: f32) -> f32 {
    if (lp(l, L_FROST) == 0.0) {
        return 0.0;
    }
    let lo = lp(l, L_FROST_THAWED);
    let hi = lp(l, L_FROST_FROZEN);
    return clamp((index - lo) / (hi - lo), 0.0, 1.0);
}

// `tile::interception_mm`.
fn interception(rain: f32, capacity: f32, ratio: f32) -> f32 {
    if (rain <= 0.0) {
        return 0.0;
    }
    var stored = 0.0;
    if (capacity > 1e-9) {
        stored = capacity * (1.0 - exp(-rain / capacity));
    }
    return min(stored + max(ratio, 0.0) * rain, rain);
}

// `pet::co2_resistance_ratio` through `tile::co2_factor`.
fn co2_factor(t: f32, pressure: f32, sensitivity: f32) -> f32 {
    let reference = gv(G_CO2_REFERENCE);
    let ppm = reference + (gv(G_CO2_PPM) - reference) * sensitivity;
    let gamma = 0.000665 * pressure;
    let svp = 0.6108 * exp(17.27 * t / (t + 237.3));
    let d = t + 237.3;
    let delta = 4098.0 * svp / (d * d);
    let u = max(gv(G_WIND), 0.0);
    let base = delta + gamma * (1.0 + 0.34 * u);
    let now = delta + gamma * (1.0 + u * (0.34 + gv(G_CO2_SLOPE) * (ppm - reference)));
    return clamp(base / now, 0.5, 1.5);
}

// `soil::cascade`: overflow of the topsoil into the subsoil and of the subsoil out.
fn cascade(s: ptr<function, St>, top: f32, sub: f32) -> f32 {
    if ((*s).soil > top) {
        (*s).subsoil += (*s).soil - top;
        (*s).soil = top;
    }
    var out = 0.0;
    if ((*s).subsoil > sub) {
        out = (*s).subsoil - sub;
        (*s).subsoil = sub;
    }
    return out;
}

// `soil::step`: returns the surface runoff; sets `f.recharge` and `f.et`.
fn soil_layers(
    l: u32,
    t: u32,
    s: ptr<function, St>,
    f: ptr<function, Fx>,
    liquid_in: f32,
    rain_in: f32,
    pet: f32,
    hours: bool,
) -> f32 {
    let fc = max(tp(t, T_FIELD_CAPACITY), 1e-9);
    let top = tp(t, T_TOP);
    let sub = tp(t, T_SUB);
    let liquid = max(liquid_in, 0.0);
    var recharge = cascade(s, top, sub);
    let w1 = clamp((*s).soil / top, 0.0, 1.0);
    let rw = lp(l, L_REPELLENCY_WETNESS);
    var dry = 0.0;
    if (rw > 0.0) {
        dry = clamp(1.0 - w1 / rw, 0.0, 1.0);
    }
    var base = tp(t, T_INFILTRATION);
    if (hours) {
        base = tp(t, T_INFILTRATION_HOURS);
    }
    let capacity = max(base * (1.0 - lp(l, L_REPELLENCY) * dry), 0.0);
    let rain = clamp(rain_in, 0.0, liquid);
    var excess = 0.0;
    if (rain > 0.0) {
        if (hours) {
            let fh = max(capacity, 0.0) / 24.0;
            for (var h = 0u; h < 24u; h++) {
                excess += max(rain * shares[h] - fh, 0.0);
            }
        } else {
            excess = rain * exp(-max(capacity, 0.0) / rain);
        }
    }
    excess = min(excess, liquid);
    let infiltrated = liquid - excess;
    let wetness = clamp(((*s).soil + (*s).subsoil) / fc, 0.0, 1.0);
    let contributing = powf(wetness, lp(l, L_BETA));
    let direct = infiltrated * contributing;
    // Saturation excess: rain on the contributing area that stays on the surface.
    let saturation = lp(l, L_SATURATION_SHARE) * contributing * clamp(rain - excess, 0.0, infiltrated);
    recharge += direct - saturation;
    (*s).soil += infiltrated - direct;
    recharge += cascade(s, top, sub);
    // Root water uptake, compensated after Jarvis (1989).
    let r1 = tp(t, T_ROOT_TOP);
    let r2 = 1.0 - r1;
    let lpr = lp(l, L_LP_RATIO);
    let f1 = clamp((*s).soil / max(lpr * top, 1e-9), 0.0, 1.0);
    let f2 = clamp((*s).subsoil / max(lpr * sub, 1e-9), 0.0, 1.0);
    let omega = r1 * f1 + r2 * f2;
    var e1 = 0.0;
    var e2 = 0.0;
    if (omega > 0.0) {
        let actual = max(pet, 0.0) * min(omega / max(lp(l, L_UPTAKE_CRITICAL), 1e-9), 1.0);
        e1 = min(actual * r1 * f1 / omega, (*s).soil);
        e2 = min(actual * r2 * f2 / omega, (*s).subsoil);
    }
    (*s).soil -= e1;
    (*s).subsoil -= e2;
    (*f).recharge = recharge;
    (*f).et = e1 + e2;
    (*f).excess = excess;
    return excess + saturation;
}

// `land::soil_and_response`.
fn soil_and_response(l: u32, t: u32, s: ptr<function, St>, f: ptr<function, Fx>, liquid_in: f32, pet: f32, hours: bool) {
    let frozen = frozen_fraction(l, (*s).frost);
    var surface = liquid_in * frozen;
    let liquid = liquid_in - surface;
    if (lp(l, L_LAYERS) != 0.0) {
        let rain = min(max((*f).rain, 0.0) * (1.0 - frozen), max(liquid, 0.0));
        surface += soil_layers(l, t, s, f, liquid, rain, pet, hours);
    } else {
        let fc = tp(t, T_FIELD_CAPACITY);
        let wetness = clamp((*s).soil / fc, 0.0, 1.0);
        (*f).recharge = liquid * powf(wetness, lp(l, L_BETA));
        (*s).soil += liquid - (*f).recharge;
        if ((*s).soil > fc) {
            (*f).recharge += (*s).soil - fc;
            (*s).soil = fc;
        }
        let et_limit = min((*s).soil / (lp(l, L_LP_RATIO) * fc), 1.0);
        (*f).et = min(max(pet, 0.0) * et_limit, (*s).soil);
        (*s).soil -= (*f).et;
    }
    let lower_zone = gv(G_LOWER_ZONE) != 0.0;
    (*s).upper += (*f).recharge;
    (*f).percolation = min(lp(l, L_PERCOLATION) * (1.0 - frozen), (*s).upper);
    (*s).upper -= (*f).percolation;
    if (lower_zone) {
        (*s).lower += (*f).percolation;
    }
    let above = max((*s).upper - lp(l, L_UPPER_THRESHOLD), 0.0);
    (*f).surface = surface;
    (*f).fast = above * lp(l, L_DRAIN0) + surface;
    (*s).upper -= (*f).fast - surface;
    (*f).interflow = (*s).upper * lp(l, L_DRAIN1);
    (*s).upper -= (*f).interflow;
    if (lower_zone) {
        (*f).baseflow = (*s).lower * lp(l, L_DRAIN2);
        (*s).lower -= (*f).baseflow;
    }
}

// `tile::step_with_sealed`; the sealed runoff is returned in `sealed`.
fn tile_step(l: u32, t: u32, s: ptr<function, St>, p_in: f32, temp: f32, pet: f32, hours: bool) -> Fx {
    var o = Fx(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let p = max(p_in, 0.0);
    let t_rain = lp(l, L_T_RAIN);
    let t_snow = lp(l, L_T_SNOW);
    var rf = 0.0;
    if (temp >= t_rain) {
        rf = 1.0;
    } else if (temp <= t_snow) {
        rf = 0.0;
    } else {
        rf = (temp - t_snow) / (t_rain - t_snow);
    }
    o.rain = p * rf * lp(l, L_RAIN_CORRECTION);
    o.snowfall = p * (1.0 - rf) * lp(l, L_SNOW_CORRECTION);
    (*s).snow += o.snowfall;
    let t_melt = lp(l, L_T_MELT);
    if (temp > t_melt) {
        o.melt = min(lp(l, L_DEGREE_DAY) * tp(t, T_MELT_SCALE) * (temp - t_melt), (*s).snow);
        (*s).snow -= o.melt;
    }
    let liquid_in = o.rain + o.melt;
    if (lp(l, L_FROST) != 0.0) {
        (*s).frost = frost_advance(l, (*s).frost, temp, (*s).snow);
    }
    let imp = tp(t, T_IMPERVIOUS);
    let pervious = 1.0 - imp;
    var disconnected = 0.0;
    if (pervious > 0.05) {
        disconnected = clamp(lp(l, L_DISCONNECTED), 0.0, 1.0);
    }
    let soaked = imp * disconnected * liquid_in;
    if (soaked > 0.0) {
        (*s).upper += soaked / pervious;
    }
    let doy = f32(cur_doy);
    let phase = (doy - gv(G_PEAK_DOY) + 182.625) / 365.25;
    let phen = 0.5 * (1.0 - cos(TAU * phase));
    let lai = tp(t, T_LAI_MIN) + (tp(t, T_LAI_MAX) - tp(t, T_LAI_MIN)) * phen;
    let capacity = gv(G_INTERCEPTION_SCALE) * tp(t, T_LAI_STORAGE) * lai;
    let intercepted = min(interception(o.rain, capacity, tp(t, T_WET_EVAP)), liquid_in);
    var co2 = 1.0;
    if (tp(t, T_CO2_ON) != 0.0) {
        co2 = co2_factor(temp, lp(l, L_PRESSURE), tp(t, T_CO2_SENSITIVITY));
    }
    let kc = tp(t, T_KC_MIN) + (tp(t, T_KC_MAX) - tp(t, T_KC_MIN)) * phen;
    let demand = max(gv(G_KC_SCALE) * kc * max(pet, 0.0) * co2 - intercepted, 0.0);
    var col = Fx(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    col.rain = clamp(o.rain - intercepted, 0.0, liquid_in - intercepted);
    soil_and_response(l, t, s, &col, liquid_in - intercepted, demand, hours);
    o.et = pervious * (intercepted + col.et);
    o.recharge = pervious * col.recharge + soaked;
    o.percolation = pervious * col.percolation;
    let sealed = imp * (1.0 - disconnected) * liquid_in;
    o.fast = sealed + pervious * col.fast;
    o.surface = sealed + pervious * col.surface;
    o.excess = pervious * col.excess;
    o.interflow = pervious * col.interflow;
    o.baseflow = pervious * col.baseflow;
    o.sealed = sealed;
    return o;
}

// `LandCover::aggregate` over the lane's tiles.
fn aggregate(first: u32, n: u32) -> St {
    var a = St(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (var k = 0u; k < n; k++) {
        let t = first + k;
        let s = load_state(t);
        let share = tp(t, T_SHARE);
        let w = share * (1.0 - tp(t, T_IMPERVIOUS));
        a.snow += share * s.snow;
        a.frost += share * s.frost;
        a.soil += w * s.soil;
        a.subsoil += w * s.subsoil;
        a.upper += w * s.upper;
        a.lower += w * s.lower;
    }
    return a;
}

fn ratio(want: f32, have: f32) -> f32 {
    if (have > 1e-12) {
        return want / have;
    }
    return 1.0;
}

// `LandCover::sync_to_column` against the column of the day's column section.
fn sync(l: u32, first: u32, n: u32) {
    let cb = gl.days * gl.lanes * 4u + l * 6u;
    let col = St(day[cb], day[cb + 1u], day[cb + 2u], day[cb + 3u], day[cb + 4u], day[cb + 5u]);
    let now = aggregate(first, n);
    let r_snow = ratio(col.snow, now.snow);
    let r_soil = ratio(col.soil, now.soil);
    let r_sub = ratio(col.subsoil, now.subsoil);
    let r_up = ratio(col.upper, now.upper);
    let r_low = ratio(col.lower, now.lower);
    if (r_snow == 1.0 && r_soil == 1.0 && r_sub == 1.0 && r_up == 1.0 && r_low == 1.0) {
        return;
    }
    let fill_lower = now.lower <= 1e-12 && col.lower > 1e-12;
    var pervious = 0.0;
    for (var k = 0u; k < n; k++) {
        let t = first + k;
        pervious += tp(t, T_SHARE) * (1.0 - tp(t, T_IMPERVIOUS));
    }
    for (var k = 0u; k < n; k++) {
        let t = first + k;
        var s = load_state(t);
        s.snow *= r_snow;
        s.soil *= r_soil;
        s.subsoil *= r_sub;
        s.upper *= r_up;
        if (fill_lower && pervious > 0.0) {
            s.lower = col.lower / pervious;
        } else {
            s.lower *= r_low;
        }
        store_state(t, s);
    }
}

// One lane over the days of the block: inputs `day[(d * lanes + l) * 4 ..]`, outputs
// `outb[(d * lanes + l) * OUT_COUNT ..]`; the evapotranspiration of every tile of the last day
// follows the outputs, then the hours of the lanes with a slot, day after day.
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let l = gid.x;
    if (l >= gl.lanes) {
        return;
    }
    let first = u32(lp(l, L_FIRST_TILE));
    let n = u32(lp(l, L_TILES));
    let slot = lp(l, L_HOURS_SLOT);
    let et_base = gl.days * gl.lanes * OUT_COUNT;
    let slot_base = et_base + gl.tiles;
    for (var d = 0u; d < gl.days; d++) {
        cur_doy = (gl.day_of_year - 1u + d) % 365u + 1u;
        let lo = gl.hours_day_lo + d;
        cur_hours_day = vec2<u32>(lo, gl.hours_day_hi + select(0u, 1u, lo < gl.hours_day_lo));
        let ib = (d * gl.lanes + l) * 4u;
        let p = day[ib];
        let temp = day[ib + 1u];
        let pet = day[ib + 2u];
        let mode = u32(day[ib + 3u]);
        if ((mode & MODE_SYNC) != 0u) {
            sync(l, first, n);
        }
        var hours = false;
        if ((mode & MODE_ENGINE_HOURS) != 0u) {
            hours = draw_hours(l, p);
        } else if ((mode & MODE_HOURS) != 0u) {
            hours = true;
            let hb = gl.days * gl.lanes * 4u + gl.lanes * 6u + l * 24u;
            for (var h = 0u; h < 24u; h++) {
                shares[h] = day[hb + h];
            }
        }
        if (slot >= 0.0) {
            let sb = slot_base + (d * gl.slots + u32(slot)) * 24u;
            for (var h = 0u; h < 24u; h++) {
                outb[sb + h] = select(0.0, shares[h], hours);
            }
        }
        var total = Fx(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for (var k = 0u; k < n; k++) {
            let t = first + k;
            var s = load_state(t);
            let f = tile_step(l, t, &s, p, temp, pet, hours);
            store_state(t, s);
            let share = tp(t, T_SHARE);
            total.sealed += share * f.sealed;
            if (d + 1u == gl.days) {
                outb[et_base + t] = f.et;
            }
            total.rain += share * f.rain;
            total.snowfall += share * f.snowfall;
            total.melt += share * f.melt;
            total.et += share * f.et;
            total.recharge += share * f.recharge;
            total.percolation += share * f.percolation;
            total.fast += share * f.fast;
            total.surface += share * f.surface;
            total.excess += share * f.excess;
            total.interflow += share * f.interflow;
            total.baseflow += share * f.baseflow;
        }
        let a = aggregate(first, n);
        let ob = (d * gl.lanes + l) * OUT_COUNT;
        outb[ob + O_RAIN] = total.rain;
        outb[ob + O_SNOWFALL] = total.snowfall;
        outb[ob + O_MELT] = total.melt;
        outb[ob + O_ET] = total.et;
        outb[ob + O_RECHARGE] = total.recharge;
        outb[ob + O_PERCOLATION] = total.percolation;
        outb[ob + O_FAST] = total.fast;
        outb[ob + O_INTERFLOW] = total.interflow;
        outb[ob + O_BASEFLOW] = total.baseflow;
        outb[ob + O_STATE] = a.snow;
        outb[ob + O_STATE + 1u] = a.soil;
        outb[ob + O_STATE + 2u] = a.subsoil;
        outb[ob + O_STATE + 3u] = a.upper;
        outb[ob + O_STATE + 4u] = a.lower;
        outb[ob + O_STATE + 5u] = a.frost;
        outb[ob + O_SEALED] = total.sealed;
        outb[ob + O_SURFACE] = total.surface;
        outb[ob + O_EXCESS] = total.excess;
    }
}
