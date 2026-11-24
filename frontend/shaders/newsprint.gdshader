// Newsprint look for the pictures of the newspaper (news.gd): the photo becomes grey ink on
// paper, printed as a 45-degree halftone screen, with part of the continuous tone kept so that
// small details stay readable. The image files stay unchanged.
shader_type canvas_item;

uniform vec4 ink : source_color = vec4(0.12, 0.11, 0.10, 1.0);
uniform vec4 paper : source_color = vec4(0.94, 0.91, 0.84, 1.0);
// Distance between two halftone dots, screen pixels.
uniform float cell_px = 3.0;
// Share of the continuous tone mixed into the dots (0 = pure halftone).
uniform float tone = 0.45;
uniform float contrast = 1.15;

void fragment() {
	vec4 c = texture(TEXTURE, UV);
	float l = dot(c.rgb, vec3(0.299, 0.587, 0.114));
	l = clamp((l - 0.5) * contrast + 0.52, 0.0, 1.0);
	// Near-white stays bare paper; newsprint never reaches full black: lift the shadows.
	l = mix(l, 1.0, smoothstep(0.84, 0.94, l));
	l = mix(0.14, 1.0, l);
	vec2 p = FRAGCOORD.xy / cell_px;
	vec2 q = vec2(p.x + p.y, p.y - p.x) * 0.70710678;
	vec2 f = fract(q) - 0.5;
	float d = length(f);
	// Dot radius from the darkness: area of the dot ~ ink coverage.
	float radius = sqrt(1.0 - l) * 0.66;
	float aa = max(fwidth(d), 0.02);
	float dots = 1.0 - smoothstep(radius - aa, radius + aa, d);
	vec3 printed = mix(paper.rgb, ink.rgb, dots);
	vec3 smooth_tone = mix(ink.rgb, paper.rgb, l);
	COLOR = vec4(mix(printed, smooth_tone, tone), c.a);
}
