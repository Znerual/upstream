// Unlit single-colour geometry (catchment outline): the vertex colour, or `ink_color` when
// `use_ink` (the ink of the interface, style.gd).
shader_type spatial;
render_mode unshaded, cull_disabled;

uniform bool use_ink = false;
uniform vec3 ink_color : source_color = vec3(0.12, 0.11, 0.09);

void fragment() {
	ALBEDO = use_ink ? ink_color : pow(COLOR.rgb, vec3(2.2));
}
