// Flat-shaded terrain with the map view on top. Vertex colour is the elevation-band colour
// (the plain terrain); UV2.x is the unit catchment (-1 outside).
//
// `view_cells` is a float texture with one texel per display cell (world x, z in cells):
//   R  value 0..1 on the legend scale (class index for class maps, snow cover for snow)
//   G  uncertainty amount 0..1 (0 certain, 1 unknown)
//   B  source kind: 0 not applicable, 1 unknown, 2 estimated, 3 measured, 4 model estimate,
//      5 map data, 6 visible
//   A  1 inside the catchment
// Uncertainty is drawn as desaturation proportional to the amount and as diagonal hatching:
// estimated and model cells hatch with their amount, unknown cells are flat grey with full
// hatching, measured cells are solid.
//
// Emphasised sites stand on a dark plate (`site_mask`, `site_plate`).
//
// Glacier ice (`ice_cells`, one texel per display cell, 0 to 1, views.gd `_apply_ice`) whitens the
// plain terrain colour before the view is applied, so ice shows wherever a view draws the terrain.
//
// Foreign units (`foreign_units`, one texel per unit, R = 1 for a unit of a neighbour; views.gd
// `set_owners`) are simulated, not governed: they are drawn greyed out and lighter, with a hatching
// across the uncertainty hatching, in every view.
//
// National borders (`border_field`, `has_borders`; main.gd `_apply_borders`, sim borders.rs): a distance field
// on a grid `border_texels` times finer than the display cells, R the distance in cells to the border of the
// player's country, G to a border between two neighbours. The screen-space derivatives of the cell position turn
// it into pixels, so a border is a line of constant width at every zoom: a light halo with a dark core for the
// national border, a thinner grey line between neighbours. It is drawn last, over the land colouring of every
// view; the labels and site plates are separate geometry drawn above it.
//
// Weather (`weather_on`, weather.gdshaderinc, weather.gd): drawn after the paper grain and before the borders during the
// season playback.
//
// mode 0: plain terrain; 1: three-colour ramp; 2: class map (`palette`, 256 x 1); 3: snow
// cover (kind 6 cells whiten the terrain by R).
//
// Print look (docs/ui-design.md, tokens in scripts/style.gd): the band colours are muted towards
// the map paper (`relief_mute`), the terrain outside the catchment fades into the paper
// (`outside_fade`), and uncertainty is drawn as thin pencil hatching.
//
// Ink wash (`wash`, 0 off to 1): view colours vary a little like pigment in water, darken along the
// borders of the units where the pigment pools, and the uncertainty hatching wobbles like a pencil
// line; a fine paper grain lies over the whole map; the border lines wobble slightly. Value noise,
// fixed to the map, so nothing moves while the camera stands.
//
// Focus (views.gd `set_focus`): `focus_units` has one texel per unit, R = 1 for a unit in focus.
// With `has_focus` everything outside the focus is faded and desaturated by `focus_dim`, and the
// focus units and the selected unit get an ink outline along their border, found with
// `unit_cells` (the unit of every display cell, `unit.u16` of the package as RG8: low, high byte).
//
// Find regions (analysis.gd): `find_units` has one texel per unit, R the severity (0 no match, else 0.1 to 1) and G = 1
// where the player does not know the value. With `has_find` the matching units take the wash from `find_low` to
// `find_high` (with `find_steps` one of four colours to `find_top`) with an ink outline around each group, the others fade to the paper, unknown ones under hatching.
// B is the region a unit counts to (0 none): a thin line runs between matching units of different regions (danger_map.gd).
shader_type spatial;

uniform sampler2D view_cells : filter_nearest, repeat_disable;
uniform sampler2D palette : filter_nearest, repeat_disable;
uniform int mode = 0;
uniform vec3 ramp_low : source_color = vec3(0.9, 0.83, 0.64);
uniform vec3 ramp_mid : source_color = vec3(0.44, 0.69, 0.54);
uniform vec3 ramp_high : source_color = vec3(0.12, 0.35, 0.54);
uniform vec3 snow_color : source_color = vec3(0.96, 0.97, 1.0);
uniform vec3 unknown_color : source_color = vec3(0.81, 0.78, 0.71);
uniform vec3 paper_color : source_color = vec3(0.90, 0.87, 0.79);
uniform vec3 outline_color : source_color = vec3(0.12, 0.11, 0.09);
uniform float relief_mute = 0.0;
uniform float outside_fade = 0.0;
uniform sampler2D unit_cells : filter_nearest, repeat_disable;
uniform bool has_unit_cells = false;
uniform sampler2D focus_units : filter_nearest, repeat_disable;
uniform bool has_focus = false;
uniform float focus_dim = 0.0;
uniform sampler2D find_units : filter_nearest, repeat_disable;
// With `has_find_areas` the texels of `find_units` stand for areas with outlines of their own, not for units: `find_areas` covers the display
// grid and holds the number of the area plus one, 0 outside. Their outlines are drawn by the layer (danger_map.gd).
uniform sampler2D find_areas : filter_nearest, repeat_disable;
uniform bool has_find_areas = false;
uniform bool has_find = false;
uniform vec3 find_low : source_color = vec3(0.95, 0.81, 0.29);
uniform vec3 find_mid : source_color = vec3(0.85, 0.55, 0.20);
uniform vec3 find_high : source_color = vec3(0.70, 0.19, 0.12);
uniform vec3 find_top : source_color = vec3(1.0, 0.0, 0.0);
uniform bool find_steps = false;
uniform float wash = 0.0;
uniform sampler2D ice_cells : filter_nearest, repeat_disable;
uniform bool has_ice = false;
uniform vec3 ice_color : source_color = vec3(0.86, 0.93, 0.98);
uniform float hatch_scale = 1.6;
uniform sampler2D foreign_units : filter_nearest, repeat_disable;
uniform bool has_foreign = false;
uniform vec3 foreign_color : source_color = vec3(0.66, 0.67, 0.70);
uniform int selected_unit = -1;
// Build mode (build_mode.gd): the hovered unit is tinted with `hover_color` (green where the
// tool can be placed, red where not), the picked unit with `pick_color`; -1 = none.
uniform float hover_unit = -1.0;
uniform vec3 hover_color : source_color = vec3(0.25, 0.85, 0.40);
uniform float pick_unit = -1.0;
uniform vec3 pick_color : source_color = vec3(1.0, 0.95, 0.45);
// Plate under the emphasised settlements and industrial sites (sites.gd): `site_mask` has one
// texel per display cell (0 none, 1 under a site, soft edges); the view colour is mixed
// towards `plate_color` by `site_plate` inside the mask and to `rim_color` along its edge, so
// pale models stand out on any view colour.
uniform sampler2D site_mask : filter_linear, repeat_disable;
uniform float site_plate = 0.0;
uniform vec3 plate_color : source_color = vec3(0.13, 0.16, 0.21);
// Light rim along the edge of the plate (where the mask passes 0.1 to 0.45).
uniform vec3 rim_color : source_color = vec3(0.96, 0.97, 0.99);

uniform sampler2D border_field : filter_linear, repeat_disable;
uniform bool has_borders = false;
// Display grid size in cells (the field covers it exactly).
uniform vec2 border_grid = vec2(1.0);
// Largest distance in the field, cells: farther texels hold it and draw no line.
uniform float border_cap = 8.0;
uniform vec3 border_color : source_color = vec3(0.55, 0.08, 0.42);
uniform vec3 border_halo : source_color = vec3(0.98, 0.95, 0.97);
uniform vec3 foreign_border_color : source_color = vec3(0.24, 0.24, 0.30);
// Half widths in pixels: core and halo of the national border, core and halo between neighbours.
uniform vec4 border_px = vec4(1.6, 3.6, 0.9, 2.2);

// The sheet around the map (continent.gd): `margin_fade` has one texel per cell corner, 0 at the catchment and 1 along
// the edge of the display grid. The land outside sinks to `sheet_level` and fades into the paper at that rate.
uniform sampler2D margin_fade : filter_nearest, repeat_disable;
uniform bool has_sheet = false;
uniform float sheet_level = 0.0;

varying vec2 v_cell;
varying float v_unit;
varying float v_margin;

// Unit of a display cell from `unit_cells` (-1 outside or without the texture).
int unit_of(ivec2 cell) {
	ivec2 sz = textureSize(unit_cells, 0);
	if (cell.x < 0 || cell.y < 0 || cell.x >= sz.x || cell.y >= sz.y) {
		return -1;
	}
	vec2 rg = texelFetch(unit_cells, cell, 0).rg;
	int u = int(rg.r * 255.0 + 0.5) + 256 * int(rg.g * 255.0 + 0.5);
	return u == 65535 ? -1 : u;
}

bool in_focus(int u) {
	if (u < 0) {
		return false;
	}
	ivec2 sz = textureSize(focus_units, 0);
	return u < sz.x && texelFetch(focus_units, ivec2(u, 0), 0).r > 0.5;
}

// Area of a point of the display grid from `find_areas`, -1 outside.
int area_of(vec2 at) {
	vec2 share = at / vec2(textureSize(unit_cells, 0));
	return int(texture(find_areas, share).r * 255.0 + 0.5) - 1;
}

// Severity (R) and gap (G) of a unit or an area in the search; zero outside.
vec2 find_of(int u) {
	if (u < 0 || u >= textureSize(find_units, 0).x) {
		return vec2(0.0);
	}
	return texelFetch(find_units, ivec2(u, 0), 0).rg;
}

float luma(vec3 c) {
	return dot(c, vec3(0.299, 0.587, 0.114));
}

float hash21(vec2 p) {
	return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Smooth value noise in 0..1.
float vnoise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}

// Weather of the season playback (weather.gd): rain hatching, snow asterisks, cloud washes, wind strokes.
#include "res://shaders/weather.gdshaderinc"

// Distance (cells) from the fragment to the nearest side of its cell that borders another unit;
// 1 when none does (or without `unit_cells`).
float unit_edge(int me, vec2 pos) {
	if (!has_unit_cells || me < 0) {
		return 1.0;
	}
	vec2 f = fract(pos);
	ivec2 cell = ivec2(floor(pos));
	float d = 1.0;
	if (unit_of(cell + ivec2(-1, 0)) != me) d = min(d, f.x);
	if (unit_of(cell + ivec2(1, 0)) != me) d = min(d, 1.0 - f.x);
	if (unit_of(cell + ivec2(0, -1)) != me) d = min(d, f.y);
	if (unit_of(cell + ivec2(0, 1)) != me) d = min(d, 1.0 - f.y);
	return d;
}

void vertex() {
	v_cell = VERTEX.xz;
	v_unit = UV2.x;
	v_margin = 0.0;
	if (has_sheet) {
		v_margin = texelFetch(margin_fade, ivec2(VERTEX.xz + vec2(0.5)), 0).r;
		VERTEX.y = mix(VERTEX.y, sheet_level, v_margin);
	}
}

void fragment() {
	vec3 base = pow(COLOR.rgb, vec3(2.2));
	// Relief print: the band colour becomes a paper-toned grey of the same lightness, a little lighter.
	vec3 tint = paper_color * (luma(base) / max(luma(paper_color), 0.01));
	base = mix(base, mix(tint, paper_color, 0.2), relief_mute);
	ivec2 size = textureSize(view_cells, 0);
	ivec2 c = clamp(ivec2(floor(v_cell)), ivec2(0), size - ivec2(1));
	if (has_ice) {
		ivec2 isz = textureSize(ice_cells, 0);
		float ice = texelFetch(ice_cells, clamp(ivec2(floor(v_cell)), ivec2(0), isz - ivec2(1)), 0).r;
		base = mix(base, ice_color, clamp(ice, 0.0, 1.0) * 0.9);
	}
	vec3 col = base;
	vec4 t = texelFetch(view_cells, c, 0);
	int kind = int(t.b + 0.5);
	if (mode != 0 && t.a > 0.5 && kind != 0) {
		vec3 vc = base;
		float amount = clamp(t.g, 0.0, 1.0);
		if (kind == 1) {
			vc = unknown_color;
		} else if (kind == 6) {
			if (mode == 3) {
				vc = mix(base, snow_color, clamp(t.r, 0.0, 1.0) * 0.92);
			}
		} else if (mode == 2) {
			vc = pow(texelFetch(palette, ivec2(int(t.r + 0.5), 0), 0).rgb, vec3(2.2));
			// Class colours as washes: a little paler and less saturated (style.gd class_color).
			vc = mix(mix(vc, vec3(luma(vc)), 0.2 * wash), paper_color, 0.25 * wash);
		} else {
			float x = clamp(t.r, 0.0, 1.0);
			vc = x < 0.5 ? mix(ramp_low, ramp_mid, x * 2.0) : mix(ramp_mid, ramp_high, x * 2.0 - 1.0);
		}
		// Ink wash: pigment variation and pooling along the unit borders.
		if (wash > 0.0 && kind != 6) {
			int unit_here = v_unit > -0.5 ? int(v_unit + 0.5) : -1;
			float pool = 1.0 - smoothstep(0.0, 0.5, unit_edge(unit_here, v_cell));
			vc *= 1.0 + wash * (0.12 * (vnoise(v_cell * 0.35) - 0.5) + 0.05 * (vnoise(v_cell * 2.3) - 0.5));
			vc *= 1.0 - wash * 0.16 * pool;
		}
		float hatch = 0.0;
		if (kind == 2 || kind == 4) {
			float grey = dot(vc, vec3(0.299, 0.587, 0.114));
			vc = mix(vc, vec3(grey), 0.85 * amount);
			hatch = amount;
		} else if (kind == 3) {
			float grey = dot(vc, vec3(0.299, 0.587, 0.114));
			vc = mix(vc, vec3(grey), 0.85 * amount);
		} else if (kind == 1) {
			hatch = 0.9;
		}
		// Pencil hatching: thin, slightly wavering lines whose darkness grows with the uncertainty.
		float u = (v_cell.x + v_cell.y) * hatch_scale + wash * 0.7 * vnoise(v_cell * 0.45);
		float g = fract(u);
		float stripe = smoothstep(0.66, 0.74, g) * (1.0 - smoothstep(0.86, 0.94, g));
		stripe *= 1.0 - wash * 0.35 * vnoise(v_cell * 1.7);
		col = mix(vc, vc * 0.55, stripe * hatch);
		if (site_plate > 0.0) {
			float m = texture(site_mask, v_cell / vec2(textureSize(site_mask, 0))).r;
			float rim = smoothstep(0.04, 0.16, m) * (1.0 - smoothstep(0.32, 0.46, m));
			col = mix(col, plate_color, site_plate * smoothstep(0.3, 0.6, m));
			col = mix(col, rim_color, 0.9 * rim * step(0.001, site_plate));
		}
	}
	if (has_foreign && v_unit > -0.5) {
		ivec2 fsz = textureSize(foreign_units, 0);
		int u = int(v_unit + 0.5);
		if (u < fsz.x && texelFetch(foreign_units, ivec2(u, 0), 0).r > 0.5) {
			// Abroad: a paper wash with a fine counter-hatching, quieter than the player's land.
			col = mix(mix(vec3(luma(col)), paper_color, 0.45), foreign_color, 0.35);
			float stripe = step(0.82, fract((v_cell.x - v_cell.y) * 0.7));
			col = mix(col, col * 0.8, stripe);
		}
	}
	if (t.a < 0.5) {
		col = mix(col, paper_color, outside_fade);
	}
	int me = v_unit > -0.5 ? int(v_unit + 0.5) : -1;
	int place = has_find_areas && has_unit_cells ? area_of(v_cell) : me;
	if (has_find && (me >= 0 || place >= 0)) {
		vec2 found = find_of(place);
		vec3 quiet = mix(vec3(luma(col)), paper_color, 0.62);
		if (found.r > 0.0) {
			float x = clamp((found.r - 0.1) / 0.9, 0.0, 1.0);
			vec3 fc = x < 0.5 ? mix(find_low, find_mid, x * 2.0) : mix(find_mid, find_high, x * 2.0 - 1.0);
			if (find_steps) {
				fc = x < 0.17 ? find_low : (x < 0.5 ? find_mid : (x < 0.83 ? find_high : find_top));
			}
			// The relief stays readable under the wash.
			col = fc * (0.82 + 0.36 * clamp(luma(base) * 2.0, 0.0, 0.5)) * (1.0 + wash * 0.14 * (vnoise(v_cell * 0.35) - 0.5));
		} else if (found.g > 0.5) {
			float stripe = smoothstep(0.62, 0.72, fract((v_cell.x + v_cell.y) * hatch_scale * 0.5));
			col = mix(quiet, quiet * 0.68, stripe);
		} else {
			col = quiet;
		}
		if (has_unit_cells && !has_find_areas && found.r > 0.0) {
			// The outline runs around a group of matching units, not around each one.
			vec2 f = fract(v_cell);
			ivec2 cell = ivec2(floor(v_cell));
			vec2 px = vec2(fwidth(v_cell.x), fwidth(v_cell.y));
			vec4 d = vec4(f.x, 1.0 - f.x, f.y, 1.0 - f.y) / px.xxyy;  // distance to the four sides, px
			ivec2 side[4] = ivec2[4](ivec2(-1, 0), ivec2(1, 0), ivec2(0, -1), ivec2(0, 1));
			bool edge = false;
			for (int i = 0; i < 4; i++) {
				if (d[i] < 1.5) {
					edge = edge || find_of(unit_of(cell + side[i])).r <= 0.0;
				}
			}
			if (edge) {
				col = outline_color;
			}
		}
	}
	bool focused = has_focus && in_focus(me);
	if (has_focus && !focused) {
		col = mix(col, mix(vec3(luma(col)), paper_color, 0.55), focus_dim);
	}
	// Ink outline on the inside of the focus units and the selected unit, about 2 px wide.
	if (has_unit_cells && me >= 0 && (focused || me == selected_unit)) {
		vec2 f = fract(v_cell);
		ivec2 cell = ivec2(floor(v_cell));
		vec2 w = vec2(fwidth(v_cell.x), fwidth(v_cell.y)) * 2.2;
		bool edge = (f.x < w.x && unit_of(cell + ivec2(-1, 0)) != me)
			|| (f.x > 1.0 - w.x && unit_of(cell + ivec2(1, 0)) != me)
			|| (f.y < w.y && unit_of(cell + ivec2(0, -1)) != me)
			|| (f.y > 1.0 - w.y && unit_of(cell + ivec2(0, 1)) != me);
		if (edge) {
			col = outline_color;
		}
	}
	if (pick_unit > -0.5 && abs(v_unit - pick_unit) < 0.5) {
		col = mix(col, pick_color, 0.55);
	}
	if (hover_unit > -0.5 && abs(v_unit - hover_unit) < 0.5) {
		col = mix(col, hover_color, 0.55);
	}
	// Paper grain over the whole map.
	col *= 1.0 + wash * 0.06 * (vnoise(v_cell * 5.0) - 0.5);
	// The weather of the season playback lies over the land, below the borders.
	col = apply_weather(col, v_cell, t.a > 0.5 ? 1.0 : 0.0);
	if (has_borders) {
		vec2 d = texture(border_field, v_cell / border_grid).rg;
		// A pen line: the distance wavers a little along the border.
		d += wash * 0.05 * (vnoise(v_cell * 0.9) - 0.5) * vec2(1.0);
		// Cells per pixel at this fragment.
		float cpp = max(max(length(dFdx(v_cell)), length(dFdy(v_cell))), 1e-5);
		vec2 px = d / cpp + vec2(step(border_cap * 0.98, d.x), step(border_cap * 0.98, d.y)) * 1e4;
		float aa = 0.75;
		float halo_f = 1.0 - smoothstep(border_px.w - aa, border_px.w + aa, px.y);
		float core_f = 1.0 - smoothstep(border_px.z - aa, border_px.z + aa, px.y);
		col = mix(col, border_halo, 0.55 * halo_f);
		col = mix(col, foreign_border_color, core_f);
		float halo_n = 1.0 - smoothstep(border_px.y - aa, border_px.y + aa, px.x);
		float core_n = 1.0 - smoothstep(border_px.x - aa, border_px.x + aa, px.x);
		col = mix(col, border_halo, 0.8 * halo_n);
		col = mix(col, border_color, core_n);
	}
	// Towards the edge of the grid the lit land gives way to the unlit paper of the sheet; borders stay. The compatibility
	// renderer turns ALBEDO and EMISSION into linear light after this function, so the two shares are weighted by their roots.
	float blank = smoothstep(0.1, 1.0, v_margin);
	if (has_borders && blank > 0.0) {
		vec2 gap = texture(border_field, v_cell / border_grid).rg;
		float cells_px = max(max(length(dFdx(v_cell)), length(dFdy(v_cell))), 1e-5);
		vec2 off = gap / cells_px + step(vec2(border_cap * 0.98), gap) * 1e4;
		blank *= smoothstep(border_px.x - 0.5, border_px.y, off.x) * smoothstep(border_px.z - 0.5, border_px.w, off.y);
	}
	EMISSION = paper_color * pow(blank, 1.0 / 2.2);
	ALBEDO = col * pow(1.0 - blank, 1.0 / 2.2);
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
