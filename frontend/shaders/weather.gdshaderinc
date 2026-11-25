// Weather of the season playback in ink (frontend/scripts/weather.gd, docs/modules/weather-map.md), included by
// terrain_view.gdshader after its noise helpers (`hash21`, `vnoise`) and applied over the land colouring, below the
// borders. Display only: the fields come from the package weather of every unit (sim weather_map.rs).
//
// `weather_days` holds one layer per day of the season, a smooth raster of `weather_texels` blocks of
// `weather_texel_cells` display cells: R rain and G snowfall (mm a day), B cloud cover (0 to 1), A wind at 2 m (m/s).
// `weather_day` is the playback position in days from the season start; a day's weather is shown fully in the middle
// of its day and blends into the next with the fields displaced along the wind (`weather_drift_cells` a day), so a
// rain area moves on with the wind instead of fading in place. On the slow days of a storm `weather_hours` (24 layers,
// mm of rain in the hour) takes over the rain by `weather_hour_mix`.
//
// Look (docs/ui-design.md, the ink rules): rain is pen hatching in rain ink that falls along its strokes, denser and
// darker with the intensity and cross-hatched in heavy rain, over a faint wash; snowfall is small ink asterisks (the
// map symbol of snow) over a paper-white wash; cloud is a pale watercolour wash with a darker rim where the pigment
// pools; wind is short tapered pen strokes drifting with it, drawn only where it blows hard. Line widths and spacings
// are in screen pixels (`weather_px` display cells per pixel), so the strokes stay pen strokes at every zoom.

uniform bool weather_on = false;
uniform sampler2DArray weather_days : filter_linear, repeat_disable;
uniform sampler2DArray weather_hours : filter_linear, repeat_disable;
uniform int weather_day_count = 1;
uniform float weather_day = 0.0;
uniform float weather_hour = 0.0;
uniform float weather_hour_mix = 0.0;
uniform vec2 weather_texels = vec2(1.0);
uniform float weather_texel_cells = 1.0;
uniform vec2 weather_wind_a = vec2(1.0, 0.0);
uniform vec2 weather_wind_b = vec2(1.0, 0.0);
uniform float weather_drift_cells = 0.0;
uniform vec2 weather_cloud_drift = vec2(0.0);
uniform float weather_time = 0.0;
uniform float weather_px = 1.0;
uniform float weather_strength = 0.0;
uniform vec3 weather_rain_ink : source_color = vec3(0.12, 0.31, 0.47);
uniform vec3 weather_snow_ink : source_color = vec3(0.34, 0.31, 0.26);
uniform vec3 weather_snow_wash : source_color = vec3(0.98, 0.97, 0.94);
uniform vec3 weather_cloud_wash : source_color = vec3(0.54, 0.50, 0.45);
uniform vec3 weather_wind_ink : source_color = vec3(0.34, 0.31, 0.26);

const float WEATHER_PI = 3.14159265;
// Ground z is foreshortened on screen by the camera tilt (sin 52 degrees, main.gd).
const float WEATHER_TILT = 0.788;

vec4 weather_layer(vec2 cell, float layer) {
	vec2 uv = cell / (weather_texels * weather_texel_cells);
	return texture(weather_days, vec3(uv, layer));
}

// Day fields at the playback position: the day in force fully over the middle half of its day, then blended into the
// next while both are displaced along their wind.
vec4 weather_fields(vec2 cell, out float blend) {
	float last = float(max(weather_day_count - 1, 0));
	float s = clamp(weather_day - 0.5, 0.0, last);
	float d0 = floor(s);
	float d1 = min(d0 + 1.0, last);
	float f = s - d0;
	blend = smoothstep(0.25, 0.75, f);
	vec4 a = weather_layer(cell - weather_wind_a * blend * weather_drift_cells, d0);
	vec4 b = weather_layer(cell + weather_wind_b * (1.0 - blend) * weather_drift_cells, d1);
	return mix(a, b, blend);
}

float weather_hour_rain(vec2 cell) {
	vec2 uv = cell / (weather_texels * weather_texel_cells);
	float h = clamp(weather_hour - 0.5, 0.0, 23.0);
	float h0 = floor(h);
	float r0 = texture(weather_hours, vec3(uv, h0)).r;
	float r1 = texture(weather_hours, vec3(uv, min(h0 + 1.0, 23.0))).r;
	return mix(r0, r1, h - h0);
}

// 0..1 visual weight of a precipitation rate in mm a day (logarithmic: 1 mm faint, 10 mm half, 60 mm full).
float weather_amount(float mm_day) {
	return clamp(log2(1.0 + max(mm_day, 0.0) / 1.5) / log2(41.0), 0.0, 1.0);
}

// One set of dashed pen hatching: strokes along `dir`, `spacing` px apart, dashes kept with probability `keep`, sliding
// along the strokes with `speed` px a second. Returns the ink coverage 0..1.
float weather_hatch(vec2 q, vec2 dir, float spacing, float keep, float speed, float seed) {
	vec2 n = vec2(-dir.y, dir.x);
	float across = dot(q, n) / spacing;
	float line = floor(across);
	float along = dot(q, dir) - weather_time * speed + hash21(vec2(line, seed)) * 61.0;
	// A hand-drawn line wavers a little.
	float off = (fract(across) - 0.5) * spacing + 0.35 * sin(along * 0.11 + line * 1.7);
	float seg = along / 13.0;
	float si = floor(seg);
	float fs = fract(seg);
	float length_ = 0.45 + 0.35 * hash21(vec2(si, line + seed));
	float dash = smoothstep(0.0, 0.08, fs) * (1.0 - smoothstep(length_ - 0.08, length_, fs));
	float kept = step(hash21(vec2(line * 1.31 + seed, si)), keep);
	float width = 0.5 + 0.25 * hash21(vec2(si + seed, line));
	return dash * kept * (1.0 - smoothstep(width, width + 0.9, abs(off)));
}

// Ink asterisks of snowfall: one per cell of 11 px where present, drifting slowly downwind and down the page.
float weather_snow_marks(vec2 q, vec2 wind, float presence) {
	vec2 qs = (q - weather_time * (vec2(0.0, 7.0) + wind * 5.0)) / 11.0;
	vec2 ci = floor(qs);
	float h = hash21(ci + vec2(3.1, 7.7));
	if (h > presence) {
		return 0.0;
	}
	vec2 centre = vec2(hash21(ci + 0.5), hash21(ci + 9.2)) * 0.5 - 0.25;
	vec2 p = (fract(qs) - 0.5 - centre) * 11.0;
	float r = length(p);
	float turn = h * WEATHER_PI;
	float d = 9.0;
	for (int k = 0; k < 3; k++) {
		float a = turn + float(k) * WEATHER_PI / 3.0;
		d = min(d, abs(dot(p, vec2(-sin(a), cos(a)))));
	}
	return (1.0 - smoothstep(0.45, 1.05, d)) * (1.0 - smoothstep(1.9, 2.7, r));
}

// Short tapered pen strokes along the wind `dir`, in rows 18 px apart, drifting with `speed` px a second; `presence`
// keeps a share of them. Returns the ink coverage 0..1.
float weather_wind_strokes(vec2 q, vec2 dir, float speed, float presence) {
	vec2 n = vec2(-dir.y, dir.x);
	vec2 w = vec2(dot(q, dir) - weather_time * speed, dot(q, n));
	float row = floor(w.y / 18.0);
	float cell_len = 70.0;
	float x = w.x + hash21(vec2(row, 4.2)) * cell_len;
	float ci = floor(x / cell_len);
	float lx = x - ci * cell_len;
	float h = hash21(vec2(row, ci));
	if (hash21(vec2(ci, row + 17.0)) > presence) {
		return 0.0;
	}
	float len_ = 24.0 + 18.0 * h;
	float t = (lx - 6.0 * h) / len_;
	if (t < 0.0 || t > 1.0) {
		return 0.0;
	}
	// A gentle arc, like a pen stroke for a gust.
	float y = w.y - (row + 0.5) * 18.0 - (h - 0.5) * 7.0 - 2.4 * sin(t * WEATHER_PI) * (h > 0.5 ? 1.0 : -1.0);
	float width = 0.2 + 0.7 * sin(t * WEATHER_PI);
	return 1.0 - smoothstep(width, width + 0.9, abs(y));
}

vec2 weather_rotate(vec2 v, float a) {
	return vec2(v.x * cos(a) - v.y * sin(a), v.x * sin(a) + v.y * cos(a));
}

// The weather over the colour `col` of the map at display cell `cell`; `inside` is 1 on the map's units.
vec3 apply_weather(vec3 col, vec2 cell, float inside) {
	if (!weather_on || weather_strength <= 0.0) {
		return col;
	}
	float strength = weather_strength * mix(0.35, 1.0, inside);
	float blend;
	vec4 f = weather_fields(cell, blend);
	float rain = f.r;
	if (weather_hour_mix > 0.0) {
		rain = mix(rain, 24.0 * weather_hour_rain(cell), weather_hour_mix);
	}
	// Screen pixels on the ground plane.
	vec2 q = vec2(cell.x, cell.y * WEATHER_TILT) / max(weather_px, 1e-4);
	float block = weather_texel_cells;

	// Cloud: a pale wash whose edge wanders with the paper noise and drifts with the wind; the pigment pools at the rim.
	vec2 pc = (cell - weather_cloud_drift) / (3.0 * block);
	float grain = 0.65 * vnoise(pc) + 0.35 * vnoise(pc * 2.7 + 5.0);
	float c = f.b + 0.38 * (grain - 0.5);
	float body = smoothstep(0.6, 0.82, c);
	float rim = smoothstep(0.6, 0.66, c) * (1.0 - smoothstep(0.66, 0.76, c));
	col = mix(col, weather_cloud_wash, strength * (0.12 * body + 0.09 * rim));

	// Rain: a faint wash and falling hatching; cross-hatched in heavy rain.
	float edge = 0.1 * (vnoise(cell / (1.5 * block) + 11.0) - 0.5);
	float ra = weather_amount(rain) + edge;
	if (ra > 0.1) {
		float a = smoothstep(0.1, 1.0, ra);
		col = mix(col, weather_rain_ink, strength * 0.07 * a);
		float keep = mix(0.25, 1.0, smoothstep(0.1, 0.7, ra));
		float ink = weather_hatch(q, normalize(vec2(0.36, 1.0)), 6.0, keep, 26.0, 0.0);
		float heavy = smoothstep(0.62, 0.9, ra);
		if (heavy > 0.0) {
			ink = max(ink, heavy * weather_hatch(q, normalize(vec2(-1.0, 0.55)), 7.0, heavy, 9.0, 5.0));
		}
		col = mix(col, weather_rain_ink, strength * ink * (0.35 + 0.45 * a));
	}

	// Snowfall: a paper-white wash and ink asterisks.
	float sa = weather_amount(f.g) + edge;
	if (sa > 0.1) {
		float a = smoothstep(0.1, 1.0, sa);
		col = mix(col, weather_snow_wash, strength * 0.22 * a);
		vec2 wind = mix(weather_wind_a, weather_wind_b, blend);
		wind = normalize(vec2(wind.x, wind.y * WEATHER_TILT) + vec2(1e-4, 0.0));
		float ink = weather_snow_marks(q, wind, mix(0.18, 0.85, a));
		col = mix(col, weather_snow_ink, strength * ink * (0.45 + 0.35 * a));
	}

	// Wind: strokes only where it blows hard; the strokes of the two days cross-fade (no turning of the pattern).
	float wp = smoothstep(2.6, 6.5, f.a);
	if (wp > 0.0) {
		float bend = 0.35 * (vnoise(cell / (6.0 * block) + 2.0) - 0.5);
		float speed = 16.0 + 4.0 * f.a;
		vec2 wa = normalize(vec2(weather_wind_a.x, weather_wind_a.y * WEATHER_TILT));
		vec2 wb = normalize(vec2(weather_wind_b.x, weather_wind_b.y * WEATHER_TILT));
		float sa_ = weather_wind_strokes(q, weather_rotate(wa, bend), speed, wp);
		float sb_ = weather_wind_strokes(q, weather_rotate(wb, bend), speed, wp);
		float ink = mix(sa_, sb_, blend);
		col = mix(col, weather_wind_ink, strength * ink * 0.55);
	}
	return col;
}
