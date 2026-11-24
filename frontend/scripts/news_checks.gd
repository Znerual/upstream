extends RefCounted
## Smoke test of the newspaper (news.gd): the front pages of the first seasons come from the
## world events of the region tables, the picture credits are complete and allowed, and the
## fonts load. Part of smoke.gd (not runnable alone with -s); returns 0 on success.

const IMAGE_DIR := "res://assets/news/"
const FONT_DIR := "res://assets/fonts/"
## Licences allowed for pictures (docs/modules/events.md): public domain, CC0, CC BY, CC BY-SA.
const LICENCE := "^(Public domain|CC0|CC BY [0-9.]+( [A-Z]+)?|CC BY-SA [0-9.]+( [A-Z]+)?)$"
const FIELDS := ["file", "title", "author", "licence", "source", "credit", "caption"]


func _fail(message: String) -> int:
	printerr("SMOKE FAIL: news: ", message)
	return 1


## `actions` is an UpstreamActions after at least the first year of seasons from 1950.
func run(actions) -> int:
	var count: int = actions.news_count()
	if count < 2:
		return _fail("expected front pages for 1950, got %d" % count)
	var first: Dictionary = actions.news_page(0)
	var stories: Array = first.get("stories", [])
	if stories.is_empty() or stories[0]["id"] != "wmo_founded":
		return _fail("first front page is not the WMO of spring 1950: " + str(first))
	for s in stories:
		if s["headline"] == "" or s["story"] == "" or (s["effects"] as PackedStringArray).is_empty():
			return _fail("story without text or effect line: " + str(s))
	if actions.news_archive().size() != count:
		return _fail("archive and page count differ")
	print("news: %d front pages, first: %s / %s" % [count, stories[0]["headline"], stories[0]["effects"][0]])
	return _check_credits()


func _check_credits() -> int:
	var cfg := ConfigFile.new()
	if cfg.load(IMAGE_DIR + "credits.cfg") != OK:
		return _fail("cannot read credits.cfg")
	var ids := _event_ids()
	var licence := RegEx.create_from_string(LICENCE)
	var bytes := 0
	for id in cfg.get_sections():
		for key in FIELDS:
			if str(cfg.get_value(id, key, "")).strip_edges() == "":
				return _fail("picture %s: empty %s" % [id, key])
		if not ids.has(id):
			return _fail("picture %s: no event with this id" % id)
		if licence.search(str(cfg.get_value(id, "licence"))) == null:
			return _fail("picture %s: licence %s not allowed" % [id, cfg.get_value(id, "licence")])
		var path := ProjectSettings.globalize_path(IMAGE_DIR + str(cfg.get_value(id, "file")))
		var image := Image.load_from_file(path)
		if image == null or image.is_empty() or image.get_width() > 640 or image.get_height() > 480:
			return _fail("picture %s: missing or larger than 640 x 480" % id)
		bytes += FileAccess.get_file_as_bytes(path).size()
	if bytes > 4 * 1024 * 1024:
		return _fail("pictures take %d bytes, more than 4 MB" % bytes)
	for f in ["UnifrakturMaguntia-Book.ttf", "OldStandard-Regular.ttf", "OldStandard-Italic.ttf", "OldStandard-Bold.ttf",
			"SourceSans3-Regular.ttf", "SourceSans3-It.ttf", "SourceSans3-Semibold.ttf", "SourceSans3-Bold.ttf"]:
		var font := FontFile.new()
		if font.load_dynamic_font(ProjectSettings.globalize_path(FONT_DIR + f)) != OK:
			return _fail("font %s does not load" % f)
	print("news: %d pictures, %.1f MB, credits complete" % [cfg.get_sections().size(), bytes / 1048576.0])
	return 0


## Event ids of the world-event tables of the checkout (common and every region).
func _event_ids() -> Dictionary:
	var ids := {}
	var regions := ProjectSettings.globalize_path("res://../regions").simplify_path()
	var entry := RegEx.create_from_string("(?m)^id = \"([^\"]+)\"")
	for region in DirAccess.get_directories_at(regions):
		var path := regions.path_join(region).path_join("world_events.toml")
		if FileAccess.file_exists(path):
			for m in entry.search_all(FileAccess.get_file_as_string(path)):
				ids[m.get_string(1)] = true
	return ids
