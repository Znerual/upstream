// River ribbons. NORMAL.xz is the sideways unit direction, UV.x the side (-1 or 1) and
// UV.y the upstream area in km2. Width follows area and the current runoff; colour runs
// from pale to deep blue with the runoff.
shader_type spatial;
render_mode unshaded, cull_disabled;

uniform float max_area_km2 = 500.0;
// Runoff relative to a typical wet-season value, 0 to about 2.
uniform float flow = 1.0;
uniform vec3 low_color : source_color = vec3(0.62, 0.80, 0.93);
uniform vec3 high_color : source_color = vec3(0.08, 0.30, 0.75);

varying float v_flow;

void vertex() {
	float share = pow(clamp(UV.y / max_area_km2, 0.0, 1.0), 0.45);
	float width = 0.12 + 0.75 * share * clamp(flow, 0.1, 2.5);
	VERTEX += vec3(NORMAL.x, 0.0, NORMAL.z) * UV.x * width * 0.5;
	v_flow = clamp(flow / 1.6, 0.0, 1.0);
}

void fragment() {
	ALBEDO = mix(low_color, high_color, v_flow);
}
