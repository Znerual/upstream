// Hourly glacier energy balance (`upstream_sim::glacier_hourly`) for a batch
// (`upstream_sim::glacier_hourly_batch`): an f32 port of `step_band`. `band_main` has one thread per elevation
// band, looping over the days of the dispatch and the hours; `unit_main` then sums the bands of a unit per day,
// one thread per unit with ice. Glaciers do not depend on the basin, so a block holds all days up to the year end.
//
// Buffers: `gp` lane, band and global parameters, then the terrain factors (365 per row); `gs` the band state;
// `day` the weather per lane and day; `gout` the outputs; `bout` the band outputs of the dispatch. The constants
// are prepended by the host.

struct Globals {
    lanes: u32,
    bands: u32,
    days: u32,
    first_day: u32,
}

@group(0) @binding(0) var<uniform> gl: Globals;
@group(0) @binding(1) var<storage, read> gp: array<f32>;
@group(0) @binding(2) var<storage, read_write> gs: array<f32>;
@group(0) @binding(3) var<storage, read> day: array<f32>;
@group(0) @binding(4) var<storage, read_write> gout: array<f32>;
@group(0) @binding(5) var<storage, read_write> bout: array<f32>;

const PI: f32 = 3.14159265358979;
const SIGMA: f32 = 5.670374e-8;

fn lp(k: u32, i: u32) -> f32 {
    return gp[k * L_COUNT + i];
}

fn bp(b: u32, i: u32) -> f32 {
    return gp[gl.lanes * L_COUNT + b * B_COUNT + i];
}

fn g(i: u32) -> f32 {
    return gp[gl.lanes * L_COUNT + gl.bands * B_COUNT + i];
}

fn terrain(row: f32, d: u32) -> f32 {
    if (row < 0.0) {
        return 1.0;
    }
    return gp[gl.lanes * L_COUNT + gl.bands * B_COUNT + G_COUNT + u32(row) * 365u + d];
}

fn over_water(t: f32) -> f32 {
    return 0.6108 * exp(17.27 * t / (t + 237.3));
}

fn over_ice(t: f32) -> f32 {
    return 0.61094 * exp(21.875 * t / (t + 265.5));
}

fn richardson_factor(r: f32) -> f32 {
    if (r < 0.01) {
        return 1.0;
    }
    if (r <= 0.2) {
        let x = 1.0 - 5.0 * r;
        return x * x;
    }
    return 0.0;
}

struct Surface {
    longwave: f32,
    sensible: f32,
    latent: f32,
    slope: f32,
}

// Exchange `x`: heat, vapour, Richardson term. Hour `h`: temperature, vapour pressure, incoming longwave.
fn surface(x: vec3<f32>, h: vec3<f32>, ts: f32) -> Surface {
    let tk = ts + 273.15;
    let stability = richardson_factor(x.z * (h.x - ts) / (h.x + 273.15));
    let es = over_ice(ts);
    let des = es * 21.875 * 265.5 / ((ts + 265.5) * (ts + 265.5));
    let latent_heat = select(LATENT_VAPORISATION, LATENT_SUBLIMATION, ts < 0.0) * 1e6;
    let heat = x.x * stability;
    let vapour = x.y * stability * latent_heat;
    let radiated = EMISSIVITY * SIGMA * tk * tk * tk;
    return Surface(
        h.z - radiated * tk,
        heat * (h.x - ts),
        vapour * (h.y - es),
        -4.0 * radiated - heat - vapour * des,
    );
}

fn offset(h: u32) -> f32 {
    let a = sin(PI * (f32(h) + 1.0 - 14.0) / 12.0);
    let b = sin(PI * (f32(h) - 14.0) / 12.0);
    return (a - b) * 12.0 / PI;
}

@compute @workgroup_size(64)
fn band_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let b = gid.x;
    if (b >= gl.bands) {
        return;
    }
    let k = u32(bp(b, B_LANE));
    let idle = bp(b, B_AREA) <= 0.0;
    let thin_mm = g(G_THIN_MM);
    let hour_mj = HOUR_MJ_PER_W;
    for (var dd = 0u; dd < gl.days; dd++) {
        let d = gl.first_day + dd;
        let ob = (dd * gl.bands + b) * OUT_COUNT;
        if (idle) {
            for (var i = 0u; i < 7u; i++) {
                bout[ob + i] = 0.0;
            }
            continue;
        }
        let ib = (d * gl.lanes + k) * D_COUNT;
        let mean_c = day[ib + D_MEAN_C];
        let sun = day[ib + D_SHORTWAVE_MJ];
        let sin_sin = day[ib + D_SIN_SIN];
        let cos_cos = day[ib + D_COS_COS];
        let sunset = day[ib + D_SUNSET];
        let half_range = day[ib + D_HALF_RANGE];
        // Hours shared by the bands: temperature departure and shortwave share.
        var departure: array<f32, 24>;
        var share: array<f32, 24>;
        let sun_sum = 2.0 * (sunset * sin_sin + cos_cos * sin(sunset));
        for (var h = 0u; h < 24u; h++) {
            departure[h] = half_range * offset(h);
            let a = clamp(PI / 12.0 * (f32(h) - 12.0), -sunset, sunset);
            let b = clamp(PI / 12.0 * (f32(h) + 1.0 - 12.0), -sunset, sunset);
            if (sun_sum > 0.0) {
                share[h] = max((b - a) * sin_sin + cos_cos * (sin(b) - sin(a)), 0.0) / sun_sum;
            } else {
                share[h] = 1.0 / 24.0;
            }
        }
        let cloud = day[ib + D_CLOUD];
        let e_scale = day[ib + D_VAPOUR_KPA] / over_water(mean_c);
        let u = max(day[ib + D_WIND] * g(G_WIND_FACTOR), 0.5);
        let sb = b * STATE;
        var swe = gs[sb];
        var liquid = gs[sb + 1u];
        var cold = gs[sb + 2u];
        var albedo_s = gs[sb + 3u];
        let ice_year = gs[sb + 5u];
        let dz = bp(b, B_DZ);
        let t = mean_c - g(G_LAPSE) * dz;
        let precip = day[ib + D_PRECIP] * max(1.0 + g(G_PRECIP_GRADIENT) * dz, 0.0) * bp(b, B_PRECIP_FACTOR);
        let e_day = e_scale * over_water(t);
        let pressure = day[ib + D_PRESSURE_KPA] * bp(b, B_PRESSURE_RATIO);
        let underlying = bp(b, B_UNDERLYING);
        let radiation = terrain(bp(b, B_RADIATION_ROW), u32(day[ib + D_DAY]));
        let rf = clamp((t - g(G_T_SNOW)) / (g(G_T_RAIN) - g(G_T_SNOW)), 0.0, 1.0);
        let rain_day = precip * rf * g(G_RAIN_CORRECTION);
        let snow_day = precip * (1.0 - rf) * g(G_SNOW_CORRECTION);
        // Albedo of the day.
        let reset = min(snow_day / g(G_RESET_MM), 1.0);
        if (swe <= 0.0 && liquid <= 0.0) {
            albedo_s = g(G_FRESH);
        } else {
            albedo_s = g(G_AGED) + (albedo_s - g(G_AGED)) * exp(-1.0 / g(G_DECAY_DAYS));
        }
        albedo_s += (g(G_FRESH) - albedo_s) * reset;
        let clear = min(1.24 * pow(10.0 * e_day / (t + 273.15), 1.0 / 7.0), 1.0);
        let sky = EMISSIVITY * (clear * (1.0 - cloud) + cloud) * SIGMA;
        let rho_u = pressure * 1000.0 / (R_DRY * (t + 273.15)) * u;
        let cs = g(G_SNOW_EXCHANGE) * rho_u;
        let ci = g(G_ICE_EXCHANGE) * rho_u;
        let x_snow = vec3<f32>(cs * CP_AIR, cs * 0.622 / pressure, g(G_SNOW_RICHARDSON) / (u * u));
        let x_ice = vec3<f32>(ci * CP_AIR, ci * 0.622 / pressure, g(G_ICE_RICHARDSON) / (u * u));
        let available = max(bp(b, B_ICE_MM) - ice_year, 0.0);
        let rain = rain_day / 24.0;
        let snowfall = snow_day / 24.0;
        let precipitation_w = (rain * C_WATER * max(t, 0.0) + snowfall * C_ICE * min(t, 0.0)) / hour_mj;
        var ts = min(t, 0.0);
        var vapour_day = 0.0;
        var melt_day = 0.0;
        var loss_day = 0.0;
        var runoff_day = 0.0;
        for (var h = 0u; h < 24u; h++) {
            swe += snowfall;
            liquid += rain;
            let on_snow = swe > 0.0;
            let t_h = t + departure[h];
            var e_sat = 0.0;
            if (t_h < 0.0) {
                e_sat = over_ice(t_h);
            } else {
                e_sat = over_water(t_h);
            }
            let tk = t_h + 273.15;
            let hour = vec3<f32>(t_h, min(e_day, e_sat), sky * tk * tk * tk * tk);
            let x = select(x_ice, x_snow, on_snow);
            let conductance = select(CONDUCTANCE_ICE, CONDUCTANCE_SNOW, on_snow);
            var albedo = underlying;
            if (on_snow) {
                albedo = albedo_s + (underlying - albedo_s) * exp(-swe / thin_mm);
            }
            let gain = (1.0 - albedo) * sun * radiation * share[h] / hour_mj + precipitation_w;
            let t_store = -cold / (C_ICE * (swe + LAYER_MM));
            var s = surface(x, hour, 0.0);
            let melting = gain + s.longwave + s.sensible + s.latent + conductance * t_store >= 0.0;
            if (melting) {
                ts = 0.0;
            } else {
                for (var i = 0u; i < ITERATIONS; i++) {
                    s = surface(x, hour, ts);
                    let q = gain + s.longwave + s.sensible + s.latent;
                    ts = clamp(ts - (q - conductance * (ts - t_store)) / (s.slope - conductance), -80.0, -1e-9);
                }
                s = surface(x, hour, ts);
            }
            let latent_heat = select(LATENT_SUBLIMATION, LATENT_VAPORISATION, melting);
            var vapour = s.latent * hour_mj / latent_heat;
            if (on_snow) {
                vapour = max(vapour, -swe);
            } else {
                vapour = max(vapour, -max(available - loss_day, 0.0));
            }
            var e = (gain + s.longwave + s.sensible) * hour_mj + vapour * latent_heat;
            vapour_day += vapour;
            if (melting) {
                let warm = min(min(-conductance * t_store * hour_mj, cold), max(e, 0.0));
                cold -= warm;
                e -= warm;
            } else {
                cold -= e;
                e = 0.0;
                if (cold < 0.0) {
                    e = -cold;
                    cold = 0.0;
                }
            }
            if (e < 0.0) {
                cold -= e;
                e = 0.0;
            }
            var ice_vapour = 0.0;
            if (on_snow) {
                if (melting) {
                    liquid += vapour;
                    if (liquid < 0.0) {
                        swe += liquid;
                        cold -= LATENT_FUSION * liquid;
                        liquid = 0.0;
                    }
                } else {
                    swe += vapour;
                }
            } else {
                ice_vapour = vapour;
            }
            let melt = min(e / LATENT_FUSION, max(swe, 0.0));
            swe -= melt;
            liquid += melt;
            melt_day += melt;
            e -= melt * LATENT_FUSION;
            // An f32 remainder of the pack is no pack.
            if (swe <= 1e-5) {
                liquid += max(swe, 0.0);
                swe = 0.0;
                let ice_melt = min(max(e, 0.0) / LATENT_FUSION, max(available - loss_day, 0.0));
                var water = ice_melt + liquid;
                liquid = 0.0;
                var loss = ice_melt;
                if (melting && ice_vapour != 0.0) {
                    water += ice_vapour;
                    if (water < 0.0) {
                        loss -= water;
                        cold -= LATENT_FUSION * water;
                        water = 0.0;
                    }
                } else {
                    loss -= ice_vapour;
                }
                loss_day += loss;
                runoff_day += water;
            } else {
                let freeze = max(min(liquid, cold / LATENT_FUSION), 0.0);
                liquid -= freeze;
                swe += freeze;
                cold = max(cold - freeze * LATENT_FUSION, 0.0);
                let out = max(liquid - g(G_HOLDING) * swe, 0.0);
                liquid -= out;
                runoff_day += out;
            }
        }
        gs[sb] = swe;
        gs[sb + 1u] = liquid;
        gs[sb + 2u] = cold;
        gs[sb + 3u] = albedo_s;
        gs[sb + 5u] = ice_year + loss_day;
        bout[ob] = rain_day;
        bout[ob + 1u] = snow_day;
        bout[ob + 2u] = vapour_day;
        bout[ob + 3u] = melt_day;
        bout[ob + 4u] = loss_day;
        bout[ob + 5u] = runoff_day;
        bout[ob + 6u] = swe + liquid;
    }
}

@compute @workgroup_size(16)
fn unit_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let k = gid.x;
    if (k >= gl.lanes) {
        return;
    }
    let first = u32(lp(k, L_FIRST_BAND));
    let n = u32(lp(k, L_BANDS));
    let area = lp(k, L_AREA);
    for (var dd = 0u; dd < gl.days; dd++) {
        var o: array<f32, 8>;
        o[6] = area;
        for (var b = first; b < first + n; b++) {
            let w = bp(b, B_WEIGHT);
            let at = (dd * gl.bands + b) * OUT_COUNT;
            for (var i = 0u; i < 6u; i++) {
                o[i] += w * bout[at + i];
            }
            o[7] += w * bout[at + 6u];
        }
        let ob = ((gl.first_day + dd) * gl.lanes + k) * OUT_COUNT;
        for (var i = 0u; i < 8u; i++) {
            gout[ob + i] = o[i];
        }
    }
}
