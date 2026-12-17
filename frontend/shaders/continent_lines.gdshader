// Coast, borders and rivers on the sheet around the map (continent.gd): pen lines of constant width on the screen.
// NORMAL.xz is the sideways direction, UV.x the side (-1 or 1), UV.y the half width in pixels, UV2.x the opacity,
// UV2.y the coarsest scale (km per pixel) at which the line is still drawn, COLOR its ink.
shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, depth_draw_never;

uniform float km_per_cell = 1.0;

varying float v_side;
varying float v_half;
varying float v_alpha;

void vertex() {
	float per_px = 2.0 / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);
	float grown = UV.y + 0.75;
	VERTEX.xz += NORMAL.xz * UV.x * grown * per_px;
	v_side = UV.x * grown;
	v_half = UV.y;
	float km_px = per_px * km_per_cell;
	v_alpha = UV2.x * (1.0 - smoothstep(0.75 * UV2.y, UV2.y, km_px));
}

void fragment() {
	ALBEDO = COLOR.rgb;
	ALPHA = v_alpha * (1.0 - smoothstep(v_half - 0.75, v_half + 0.75, abs(v_side)));
}
