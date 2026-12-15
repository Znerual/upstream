// Temperature-index glaciers of a basin day for a batch (`upstream_sim::glacier_batch`), one thread
// per glacier lane (a unit with ice of one basin or member) looping over the days of the block and
// the elevation bands: an f32 port of `Glacier::step_on_day` on the temperature-index path with
// `Snowpack::step` (degree-day melt, liquid retention, refreezing, the snow albedo scheme) and the
// ice melt of the bare band, limited by the band's ice.
//
// Buffers: `gp` holds the lane parameters (`GL_COUNT` per lane), then the band parameters
// (`GB_COUNT` per band) and the global parameters; `gs` the band state (6 per band); `day` the land
// inputs (P, T, PET, mode per land lane and day); `gout` the outputs (`GOUT_COUNT` per lane and day).
// The index constants are prepended by the host.

struct Globals {
    lanes: u32,
    day_of_year: u32,
    tiles: u32,
    flags: u32,
    hours_day_lo: u32,
    hours_day_hi: u32,
    hours_seed_lo: u32,
    hours_seed_hi: u32,
    days: u32,
    slots: u32,
    glanes: u32,
    gbands: u32,
    g: array<vec4<f32>, 2>,
}

@group(0) @binding(0) var<uniform> gl: Globals;
@group(0) @binding(1) var<storage, read> gp: array<f32>;
@group(0) @binding(2) var<storage, read_write> gs: array<f32>;
@group(0) @binding(3) var<storage, read> day: array<f32>;
@group(0) @binding(4) var<storage, read_write> gout: array<f32>;

fn glp(k: u32, i: u32) -> f32 {
    return gp[k * GL_COUNT + i];
}

fn gbp(b: u32, i: u32) -> f32 {
    return gp[gl.glanes * GL_COUNT + b * GB_COUNT + i];
}

fn ggp(i: u32) -> f32 {
    return gp[gl.glanes * GL_COUNT + gl.gbands * GB_COUNT + i];
}

@compute @workgroup_size(64)
fn glacier_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let k = gid.x;
    if (k >= gl.glanes) {
        return;
    }
    let land = u32(glp(k, GL_LAND_LANE));
    let first = u32(glp(k, GL_FIRST_BAND));
    let n = u32(glp(k, GL_BANDS));
    let area = glp(k, GL_AREA);
    let t_rain = ggp(GG_T_RAIN);
    let t_snow = ggp(GG_T_SNOW);
    let factor = ggp(GG_SNOW_FACTOR);
    let t_melt = ggp(GG_T_MELT);
    for (var d = 0u; d < gl.days; d++) {
        let ib = (d * gl.lanes + land) * 4u;
        let p_unit = max(day[ib], 0.0);
        let t_unit = day[ib + 1u];
        var o: array<f32, 8>;
        o[6] = area;
        var snow_sum = 0.0;
        for (var j = 0u; j < n; j++) {
            let b = first + j;
            let sb = b * 6u;
            var swe = gs[sb];
            var liquid = gs[sb + 1u];
            var albedo = gs[sb + 2u];
            var t_acc = gs[sb + 3u];
            var ice_year = gs[sb + 4u];
            let barea = gbp(b, GB_AREA);
            if (area > 0.0 && barea > 0.0) {
                let w = gbp(b, GB_WEIGHT);
                let dz = gbp(b, GB_DZ);
                let t = t_unit - ggp(GG_LAPSE) * dz;
                let precip = p_unit * max(1.0 + ggp(GG_PRECIP_GRADIENT) * dz, 0.0)
                    * gbp(b, GB_PRECIP_FACTOR);
                // Snowpack::step.
                var rf = 0.0;
                if (t >= t_rain) {
                    rf = 1.0;
                } else if (t <= t_snow) {
                    rf = 0.0;
                } else {
                    rf = (t - t_snow) / (t_rain - t_snow);
                }
                let rain = precip * rf * ggp(GG_RAIN_CORRECTION);
                let snowfall = precip * (1.0 - rf) * ggp(GG_SNOW_CORRECTION);
                let reset = min(snowfall / ggp(GG_RESET_MM), 1.0);
                let aged = ggp(GG_AGED);
                let fresh = ggp(GG_FRESH);
                if (ggp(GG_BROCK) != 0.0) {
                    if (swe <= 0.0 && liquid <= 0.0) {
                        t_acc = 0.0;
                    } else {
                        t_acc += max(t, 0.0);
                    }
                    t_acc *= 1.0 - reset;
                    albedo = clamp(ggp(GG_BROCK_P1) - ggp(GG_BROCK_P2) * log(max(t_acc, 1.0)) / log(10.0), aged, 0.85);
                } else {
                    if (swe <= 0.0 && liquid <= 0.0) {
                        albedo = fresh;
                    } else {
                        albedo = aged + (albedo - aged) * exp(-1.0 / ggp(GG_DECAY_DAYS));
                    }
                    albedo += (fresh - albedo) * reset;
                }
                swe += snowfall;
                liquid += rain;
                let thin = exp(-swe / ggp(GG_THIN_MM));
                let f_albedo = albedo + (gbp(b, GB_UNDERLYING_ALBEDO) - albedo) * thin;
                var scale = 1.0;
                if (ggp(GG_DD_REFERENCE_ON) != 0.0) {
                    scale = (1.0 - f_albedo) / (1.0 - ggp(GG_DD_REFERENCE));
                }
                let potential = factor * scale * max(t - t_melt, 0.0);
                let melt = min(potential, swe);
                swe -= melt;
                liquid += melt;
                if (t < t_melt) {
                    let refreeze = min(ggp(GG_REFREEZE) * factor * (t_melt - t), liquid);
                    liquid -= refreeze;
                    swe += refreeze;
                }
                var unmet = 0.0;
                if (potential > 0.0 && swe <= 0.0) {
                    unmet = clamp(1.0 - melt / potential, 0.0, 1.0);
                }
                let outflow = max(liquid - ggp(GG_HOLDING) * swe, 0.0);
                liquid -= outflow;
                if (swe <= 1e-12 && liquid <= 1e-12) {
                    swe = 0.0;
                    liquid = 0.0;
                }
                if (swe > 0.0) {
                    unmet = 0.0;
                }
                // Ice of the bare band.
                var ice_potential = 0.0;
                if (t > ggp(GG_ICE_THRESHOLD)) {
                    ice_potential = gbp(b, GB_ICE_FACTOR) * t;
                }
                let available = max(gbp(b, GB_ICE_MM) - ice_year, 0.0);
                var ice_melt = 0.0;
                if (swe <= 0.0) {
                    ice_melt = min(ice_potential * unmet, available);
                }
                ice_year += ice_melt;
                o[0] += w * rain;
                o[1] += w * snowfall;
                o[3] += w * melt;
                o[4] += w * ice_melt;
                o[5] += w * (outflow + ice_melt);
                gs[sb] = swe;
                gs[sb + 1u] = liquid;
                gs[sb + 2u] = albedo;
                gs[sb + 3u] = t_acc;
                gs[sb + 4u] = ice_year;
            }
            snow_sum += barea * (swe + liquid);
        }
        if (area > 0.0) {
            o[7] = snow_sum / area;
        }
        let ob = (d * gl.glanes + k) * GOUT_COUNT;
        for (var i = 0u; i < 8u; i++) {
            gout[ob + i] = o[i];
        }
    }
}
