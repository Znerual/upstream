// Flat-shaded terrain. Vertex colour is the elevation-band colour; UV.x is the band index
// (-1 outside the catchment) and UV2.x the unit catchment (-1 outside). Per-unit values
// come from `unit_data`, a texture with one texel per unit: row 0 holds the selected
// layer normalised to 0..1, row 1 the snow cover 0..1.
//
// layer_mode 0: elevation-band colours with snow whitening; 1: three-colour ramp of the
// selected layer (colours given in `ramp_*`).
shader_type spatial;

uniform sampler2D unit_data : filter_nearest, repeat_disable;
uniform int layer_mode = 0;
uniform vec3 ramp_low : source_color = vec3(0.9, 0.83, 0.64);
uniform vec3 ramp_mid : source_color = vec3(0.44, 0.69, 0.54);
uniform vec3 ramp_high : source_color = vec3(0.12, 0.35, 0.54);
uniform vec3 snow_color : source_color = vec3(0.96, 0.97, 1.0);
// Build mode (build_mode.gd): the hovered unit is tinted with `hover_color` (green where the
// tool can be placed, red where not), the picked unit with `pick_color`; -1 = none.
uniform float hover_unit = -1.0;
uniform vec3 hover_color : source_color = vec3(0.25, 0.85, 0.40);
uniform float pick_unit = -1.0;
uniform vec3 pick_color : source_color = vec3(1.0, 0.95, 0.45);

varying float v_value;
varying float v_cover;
varying float v_known;
varying float v_unit;

void vertex() {
	v_value = 0.0;
	v_cover = 0.0;
	v_known = 0.0;
	v_unit = UV2.x;
	if (UV2.x > -0.5) {
		int id = int(UV2.x + 0.5);
		v_value = texelFetch(unit_data, ivec2(id, 0), 0).r;
		v_cover = texelFetch(unit_data, ivec2(id, 1), 0).r;
		v_known = 1.0;
	}
}

void fragment() {
	vec3 base = pow(COLOR.rgb, vec3(2.2));
	if (layer_mode == 1 && v_known > 0.5) {
		float t = clamp(v_value, 0.0, 1.0);
		ALBEDO = t < 0.5 ? mix(ramp_low, ramp_mid, t * 2.0) : mix(ramp_mid, ramp_high, t * 2.0 - 1.0);
	} else {
		ALBEDO = mix(base, snow_color, v_cover * 0.92);
	}
	if (abs(v_unit - pick_unit) < 0.5 && pick_unit > -0.5) {
		ALBEDO = mix(ALBEDO, pick_color, 0.55);
	}
	if (abs(v_unit - hover_unit) < 0.5 && hover_unit > -0.5) {
		ALBEDO = mix(ALBEDO, hover_color, 0.55);
	}
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
