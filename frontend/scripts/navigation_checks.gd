extends SceneTree
## Check of moving the map (main.gd, docs/ui-design.md 4.7 "Moving the map") in the real game with input events: the
## wheel zooms in even steps and keeps the ground under the pointer, a drag follows the hand, goes on over the panels and
## ends there too, the map glides on after a quick drag and stays put after a slow one, and the view never leaves the
## continent. Prints NAVIGATION OK. Run:
##   godot --headless --path frontend -s res://scripts/navigation_checks.gd

const FRAME := 1.0 / 60.0

var failures := PackedStringArray()
var main: Node


func _init() -> void:
	_run()


func _run() -> void:
	# A headless window starts too small to leave room for the map between the docks.
	# The introduction would lie over the middle of the map and take the presses.
	OS.set_environment("UPSTREAM_INTRO", "0")
	OS.set_environment("UPSTREAM_TUTORIAL", "0")
	await process_frame
	root.size = Vector2i(1440, 810)
	var scene: Node = load("res://scenes/main.tscn").instantiate()
	root.add_child(scene)
	current_scene = scene
	for i in 12000:
		await process_frame
		if scene.get("intro") != null:
			main = scene
			break
	if main == null:
		failures.append("the game did not start")
	else:
		for i in 5:
			await process_frame
		# The frames of the game stand still: the check moves the map with frames of its own length.
		main.set_process(false)
		main.weather.stop()
		_check_wheel()
		_check_drag()
		_check_edge()
	for f in failures:
		printerr("NAVIGATION FAIL " + f)
	if failures.is_empty():
		print("NAVIGATION OK")
	quit(0 if failures.is_empty() else 1)


func _frames(n: int) -> void:
	for i in n:
		main._process(FRAME)


## Point of the plane through the middle of the view that lies under a point of the screen.
func _ground(at: Vector2) -> Vector2:
	var origin: Vector3 = main.camera.project_ray_origin(at)
	var direction: Vector3 = main.camera.project_ray_normal(at)
	var level: float = (main.camera.position - main.camera.transform.basis.z * main._camera_back).y
	var hit := origin + direction * ((level - origin.y) / direction.y)
	return Vector2(hit.x, hit.z)


func _button(button: MouseButton, pressed: bool, at: Vector2) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = button
	event.pressed = pressed
	event.position = at
	event.global_position = at
	root.push_input(event)


func _motion(relative: Vector2, at: Vector2) -> void:
	var event := InputEventMouseMotion.new()
	event.relative = relative
	event.position = at
	event.global_position = at
	event.button_mask = MOUSE_BUTTON_MASK_LEFT
	root.push_input(event)


func _expect(ok: bool, text: String) -> void:
	if not ok:
		failures.append(text)


func _check_wheel() -> void:
	var at: Vector2 = main.layout.free_rect().get_center() + Vector2(90.0, -60.0)
	var size: float = main.camera.size
	var ground := _ground(at)
	_button(MOUSE_BUTTON_WHEEL_UP, true, at)
	_button(MOUSE_BUTTON_WHEEL_UP, false, at)
	var last := size
	var largest := 1.0
	for i in 60:
		_frames(1)
		_expect(main.camera.size <= last + 1e-4, "the zoom swings back")
		largest = maxf(largest, last / main.camera.size)
		last = main.camera.size
	var step: float = main._wheel_step()
	_expect(absf(main.camera.size / (size * step) - 1.0) < 0.001, "one step of the wheel gives %.3f instead of %.3f" % [main.camera.size / size, step])
	_expect(largest < 1.05, "the zoom jumps by %.3f in one frame" % largest)
	var px: float = main.camera.size / root.get_visible_rect().size.y
	_expect(_ground(at).distance_to(ground) < 2.0 * px, "the ground under the pointer moves by %.1f px" % (_ground(at).distance_to(ground) / px))


func _check_drag() -> void:
	var at: Vector2 = main.layout.free_rect().get_center()
	var px: float = main.camera.size / root.get_visible_rect().size.y
	var ground := _ground(at)
	_button(MOUSE_BUTTON_LEFT, true, at)
	# Far to the left, over the dock of the map views.
	var target := Vector2(40.0, at.y)
	for i in 20:
		var from := at.lerp(target, i / 20.0)
		var to := at.lerp(target, (i + 1) / 20.0)
		_motion(to - from, to)
		_frames(1)
	_expect(_ground(target).distance_to(ground) < 2.0 * px, "the map is %.1f px behind the hand over a panel" % (_ground(target).distance_to(ground) / px))
	_button(MOUSE_BUTTON_LEFT, false, target)
	_expect(not main._dragging, "a drag that ends over a panel does not end")
	var released := _ground(target)
	_frames(90)
	_expect(_ground(target).distance_to(released) > 5.0 * px, "the map does not glide after a quick drag")
	var rest := _ground(target)
	_frames(10)
	_expect(_ground(target).distance_to(rest) < 0.01 * px, "the glide does not end")
	_button(MOUSE_BUTTON_LEFT, true, at)
	_motion(Vector2(30.0, 0.0), at + Vector2(30.0, 0.0))
	_frames(1)
	# The hand rests before it lets go.
	_frames(30)
	var still := _ground(at)
	_button(MOUSE_BUTTON_LEFT, false, at + Vector2(30.0, 0.0))
	_frames(30)
	_expect(_ground(at).distance_to(still) < 1.0 * px, "the map moves on after a drag that had come to rest")


func _check_edge() -> void:
	var at: Vector2 = main.layout.free_rect().get_center()
	for i in 40:
		_button(MOUSE_BUTTON_WHEEL_DOWN, true, at)
	_frames(200)
	_expect(absf(main.camera.size - main.max_size) < 0.01 * main.max_size, "the wheel does not reach the whole continent")
	main._pan(Vector2(1e5, -1e5))
	_frames(2)
	if main.continent != null:
		_expect(main.continent.box.grow(1.0).has_point(_ground(at)), "the view leaves the continent")
