// Flat-shaded terrain. Vertex colour is the elevation-band colour; UV.x is the band
// index (-1 outside the catchment). Snow water equivalent per band whitens the faces.
shader_type spatial;

const int MAX_BANDS = 16;

uniform float snow_mm[MAX_BANDS];
// Snow water equivalent at which the cover is 63 % (1 - 1/e), mm.
uniform float snow_scale = 40.0;
uniform vec3 snow_color : source_color = vec3(0.96, 0.97, 1.0);

varying float v_cover;

void vertex() {
	int band = int(UV.x + 0.5);
	v_cover = 0.0;
	if (UV.x > -0.5 && band < MAX_BANDS) {
		v_cover = 1.0 - exp(-max(snow_mm[band], 0.0) / snow_scale);
	}
}

void fragment() {
	vec3 base = pow(COLOR.rgb, vec3(2.2));
	ALBEDO = mix(base, snow_color, v_cover * 0.92);
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
