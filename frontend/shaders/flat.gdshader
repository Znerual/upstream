// Unlit single-colour geometry (catchment outline).
shader_type spatial;
render_mode unshaded, cull_disabled;

void fragment() {
	ALBEDO = pow(COLOR.rgb, vec3(2.2));
}
