// River ribbons. NORMAL.xz is the sideways unit direction, UV.x the side (-1 or 1), UV.y
// the upstream area in km2 (unused) and UV2.x the unit catchment of the point. Width and colour
// follow the outflow of the unit's reach in m3/s, read from `unit_flow` (one texel per
// unit).
shader_type spatial;
render_mode unshaded, cull_disabled;

uniform sampler2D unit_flow : filter_nearest, repeat_disable;
// Outflow drawn at the reference width, m3/s.
uniform float reference_m3s = 40.0;
uniform vec3 low_color : source_color = vec3(0.62, 0.80, 0.93);
uniform vec3 high_color : source_color = vec3(0.08, 0.30, 0.75);
// Focus (views.gd `set_focus`): reaches of units outside the focus fade towards `paper_color`.
uniform sampler2D focus_units : filter_nearest, repeat_disable;
uniform bool has_focus = false;
uniform float focus_dim = 0.0;
uniform vec3 paper_color : source_color = vec3(0.90, 0.87, 0.79);

varying float v_flow;
varying float v_unit;

void vertex() {
	float q = 0.0;
	if (UV2.x > -0.5) {
		q = texelFetch(unit_flow, ivec2(int(UV2.x + 0.5), 0), 0).r;
	}
	float share = pow(clamp(q / reference_m3s, 0.0, 2.5), 0.45);
	float width = 0.12 + 0.8 * share;
	VERTEX += vec3(NORMAL.x, 0.0, NORMAL.z) * UV.x * width * 0.5;
	v_flow = clamp(sqrt(q / reference_m3s), 0.0, 1.0);
	v_unit = UV2.x;
}

void fragment() {
	vec3 col = mix(low_color, high_color, v_flow);
	if (has_focus) {
		int u = int(v_unit + 0.5);
		ivec2 sz = textureSize(focus_units, 0);
		bool inside = v_unit > -0.5 && u < sz.x && texelFetch(focus_units, ivec2(u, 0), 0).r > 0.5;
		if (!inside) {
			col = mix(col, paper_color, 0.55 * focus_dim);
		}
	}
	ALBEDO = col;
}
