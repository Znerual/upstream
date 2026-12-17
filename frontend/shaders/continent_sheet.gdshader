// The sheet around the map (continent.gd): paper for the land, a pale ink wash for the sea with water lines
// along the shore. `water` is the signed distance to the shore (regions/common/continents/*-water.png: 128 at the
// shore, one step `step_km`, larger in the water) over the box `box_km` (west, south, east, north).
shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;

uniform sampler2D water : filter_linear, repeat_disable;
uniform vec4 box_km;
uniform float step_km = 1.0;
// Upper-left corner of the display grid, km, and km per world unit.
uniform vec2 origin_km;
uniform float km_per_cell = 1.0;
uniform vec3 paper_color : source_color = vec3(0.90, 0.87, 0.79);
uniform vec3 water_color : source_color = vec3(0.56, 0.71, 0.81);
// The drawing dissolves into blank paper over this distance from the edge of the box, km.
uniform float edge_km = 260.0;

varying vec2 v_km;

float hash21(vec2 p) {
	return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float vnoise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}

void vertex() {
	v_km = origin_km + vec2(VERTEX.x, -VERTEX.z) * km_per_cell;
}

void fragment() {
	vec2 uv = vec2((v_km.x - box_km.x) / (box_km.z - box_km.x), (box_km.w - v_km.y) / (box_km.w - box_km.y));
	vec2 inside = min(v_km - box_km.xy, box_km.zw - v_km);
	float edge = smoothstep(0.0, edge_km, min(inside.x, inside.y) + 60.0 * (vnoise(v_km / 90.0) - 0.5));
	float d = (texture(water, clamp(uv, vec2(0.0), vec2(1.0))).r * 255.0 - 128.0) * step_km;
	float km_px = max(max(length(dFdx(v_km)), length(dFdy(v_km))), 1e-4);
	float sea = smoothstep(-0.6 * max(km_px, 1.0), 0.6 * max(km_px, 1.0), d);
	// Pigment pools along the shore and thins out on the open water.
	float wash = 0.26 + 0.34 * exp(-max(d, 0.0) / 28.0) + 0.10 * (vnoise(v_km / 70.0) - 0.5) + 0.05 * (vnoise(v_km / 17.0) - 0.5);
	// Water lines: three fine pen lines that follow the shore, about 6, 14 and 25 pixels off it and never closer than the
	// raster can place them.
	float lines = 0.0;
	float unit = max(km_px, 0.8);
	for (int i = 0; i < 3; i++) {
		float at = (float[3](6.0, 14.0, 25.0))[i] * unit;
		float w = abs(d + 1.2 * unit * (vnoise(v_km / (9.0 * unit)) - 0.5) - at) / km_px;
		lines += (1.0 - smoothstep(0.35, 1.25, w)) * (0.30 - 0.08 * float(i)) * step(at, 110.0);
	}
	float amount = sea * clamp(wash + lines, 0.0, 1.0) * edge;
	ALBEDO = mix(paper_color, water_color, amount);
}
