// Procedural settlement and industry models: flat-shaded vertex colours. Parts with vertex
// alpha 0.5 (roofs, tank tops, chimney caps) take `accent_color` when `accent_amount` is
// above zero; `dim` fades a model to grey so that the emphasised kind stands out; `emphasis`
// lightens the other parts (walls, yards) so that the model reads on the dark plate under it.
//
// Grow-in: every vertex carries the index of its building in UV.x and the ground height under it
// in UV.y (sites.rs). Buildings with an index at or above `grow_from` rise out of the ground while
// `grow_t` runs from 0 to 1 (sites.gd animates it when a town grows or a works opens).
shader_type spatial;

uniform vec3 accent_color : source_color = vec3(0.7, 0.35, 0.27);
uniform float accent_amount = 0.0;
uniform float dim = 0.0;
uniform float glow = 0.0;
uniform float emphasis = 0.0;
uniform float grow_from = 1e9;
uniform float grow_t = 1.0;

void vertex() {
	if (UV.x >= grow_from - 0.5) {
		float t = clamp(grow_t, 0.0, 1.0);
		// Ease out: fast start, soft landing.
		t = 1.0 - (1.0 - t) * (1.0 - t);
		VERTEX.y = mix(UV.y, VERTEX.y, t);
	}
}

void fragment() {
	vec3 base = pow(COLOR.rgb, vec3(2.2));
	float marked = 1.0 - step(0.75, COLOR.a);
	vec3 col = mix(base, vec3(0.92, 0.93, 0.95), 0.45 * emphasis * (1.0 - marked));
	col = mix(col, accent_color, accent_amount * marked);
	float grey = dot(col, vec3(0.299, 0.587, 0.114));
	col = mix(col, vec3(grey * 0.9 + 0.08), dim);
	col = mix(col, vec3(1.0, 0.95, 0.7), glow);
	ALBEDO = col;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
