@tool
extends StyleBox
## Hand-drawn ink box of the interface (docs/ui-design.md, "Ink"): a paper or wash fill with an
## irregular edge and pen strokes that wobble a little, overshoot at the corners and are drawn twice
## (a firm stroke and a faint second pass), as a line drawn with a dip pen. The wobble is a fixed
## function of the box size and `seed`, so a box keeps its shape while its size stays the same.
##
## Used by the theme (style.gd `build_theme`, saved in assets/theme/upstream.tres) for panels,
## windows, buttons, tabs and boxes; `Style.ink_box` makes one in code.

enum Edge { ALL, BOTTOM, LEFT, NONE }

## Fill colour (transparent: no fill).
@export var bg_color := Color(0, 0, 0, 0)
## Pen colour and width in pixels.
@export var ink_color := Color(0.118, 0.106, 0.09)
@export var ink_width := 1.2
## Which edges carry a pen line.
@export var edge := Edge.ALL
## Largest sideways deviation of a stroke, pixels.
@export var wobble := 0.9
## The fill follows a wobbling outline (an ink wash) instead of the straight rectangle.
@export var wash := false
## A soft offset shadow under the box (paper lying on the map).
@export var shadow := false
## Variation of the shape between boxes of the same size.
@export var seed := 0.0


func _draw(item: RID, rect: Rect2) -> void:
	var s := seed + rect.size.x * 0.013 + rect.size.y * 0.029
	if shadow:
		var back := _outline(rect.grow(1.0), s + 3.0, wobble * 1.5)
		var off := PackedVector2Array()
		for p in back:
			off.append(p + Vector2(2.5, 3.5))
		RenderingServer.canvas_item_add_polygon(item, off, PackedColorArray([Color(0.16, 0.12, 0.06, 0.14)]))
	if bg_color.a > 0.0:
		if wash:
			RenderingServer.canvas_item_add_polygon(item, _outline(rect, s, wobble * 1.4), PackedColorArray([bg_color]))
		else:
			RenderingServer.canvas_item_add_rect(item, rect, bg_color)
	if ink_width <= 0.0 or ink_color.a <= 0.0 or edge == Edge.NONE:
		return
	var a := rect.position
	var b := Vector2(rect.end.x, rect.position.y)
	var c := rect.end
	var d := Vector2(rect.position.x, rect.end.y)
	match edge:
		Edge.ALL:
			_stroke(item, a, b, s)
			_stroke(item, b, c, s + 1.3)
			_stroke(item, c, d, s + 2.1)
			_stroke(item, d, a, s + 3.7)
		Edge.BOTTOM:
			_stroke(item, d, c, s)
		Edge.LEFT:
			_stroke(item, a, d, s)


## A pen stroke from `p` to `q`: overshoots both ends a little, wobbles sideways, and has a faint
## second pass beside it.
func _stroke(item: RID, p: Vector2, q: Vector2, s: float) -> void:
	var length := p.distance_to(q)
	if length < 1.0:
		return
	var dir := (q - p) / length
	var side := Vector2(-dir.y, dir.x)
	var over := minf(2.5, length * 0.05)
	var start := p - dir * over * (0.4 + 0.6 * _n(s, 0.3))
	var span := length + over * (1.0 + _n(s, 2.9))
	var count := maxi(3, int(span / 14.0))
	var line := PackedVector2Array()
	var echo := PackedVector2Array()
	for i in count + 1:
		var t := float(i) / count
		var w := _wave(t * span, s) * wobble
		line.append(start + dir * span * t + side * w)
		echo.append(start + dir * span * t + side * (w * 0.6 + 0.7))
	RenderingServer.canvas_item_add_polyline(item, line, PackedColorArray([ink_color]), ink_width, true)
	RenderingServer.canvas_item_add_polyline(item, echo, PackedColorArray([Color(ink_color, ink_color.a * 0.3)]), maxf(ink_width * 0.6, 0.6), true)


## Closed wobbling outline of `rect` for a wash fill.
func _outline(rect: Rect2, s: float, amount: float) -> PackedVector2Array:
	var out := PackedVector2Array()
	var corners := [rect.position, Vector2(rect.end.x, rect.position.y), rect.end, Vector2(rect.position.x, rect.end.y)]
	for k in 4:
		var p: Vector2 = corners[k]
		var q: Vector2 = corners[(k + 1) % 4]
		var length := p.distance_to(q)
		var dir := (q - p) / maxf(length, 0.001)
		var side := Vector2(dir.y, -dir.x)  # outwards
		var count := maxi(2, int(length / 18.0))
		for i in count:
			var t := float(i) / count
			out.append(p + dir * length * t + side * _wave(t * length, s + k * 1.7) * amount)
	return out


## Smooth wobble in -1..1 along a stroke (two incommensurate sines).
static func _wave(x: float, s: float) -> float:
	return 0.6 * sin(x * 0.11 + s * 3.1) + 0.4 * sin(x * 0.047 + s * 7.3)


## A fixed pseudo-random number in 0..1.
static func _n(s: float, k: float) -> float:
	return fposmod(sin(s * 12.9898 + k * 78.233) * 43758.5453, 1.0)
