"""The editor's scenery tools, over the playground.

    bevy-remote-driver plans/scenery.py

- Palette: Scenery mode starts on Floor and chooses the tool; New and Clone wait for a chosen
  exemplar. The fixture tool has no options above its list. A tool lists its
  exemplars, the abstract ones they extend too; the filter narrows the list and its × empties it;
  Clone copies the chosen wall, chosen, and undo takes the copy out, as it does New's wall, which
  extends the wall chosen in its dialog (`new_dialog.png`, checked by eye);
  returning to a tool keeps its choice.
- Floors: a drag places one, undoably, and Escape cancels an outline begun by a click. Checked by
  eye in `floor_drag.png`: the outline covers whole tiles; and in `floor_placed.png`: the floor.
- Terrain effects: a drag draws one, undoably, and Escape cancels a drag. Checked by eye in
  `terrain_effect_drag.png`: the outline covers whole cells of the tile grid; and in
  `terrain_effect_drawn.png`: a road there.
- Rects: a drag selects a rect of whole cells, and Escape cancels a drag, keeping the rect selected.
  Checked by eye in `rect_selected.png`: the rect's outline on the tile grid's lines.
- Cutaways: the rect tool draws, moves, chooses and deletes one, undoably. Checked by eye in
  `cutaway_drawn.png`: a square on each of its corners and edges.
- Walls: a click places a wall and a drag a row, undoably, rebuilding the navigation mesh; the
  wall a release would replace is hidden; `(erase)` erases one; Escape cancels a drag. Save writes
  the precinct (restored afterwards) and a new one (deleted afterwards), whose ground is navigated
  though it had no file, and which saving lists in the realm's index (restored afterwards). ] and the rotate button turn the walls, . and , step the tier. Cut hides
  what is above the tier, and shows it again.
- Fixtures: a click places one, undoably, and a drag turns it on a dial shown on every drag;
  Escape cancels a drag, ] turns the fixtures, Save writes the precinct (restored afterwards).
- Actors: hovering shows the chosen actor and its footprint; a drag turns and places it, standing
  on the ground, undoably; Save writes the precinct (restored afterwards).
- Selection: hovering outlines a fixture or an actor and a click selects it; the Show menu's
  Portraits shows the selected actor's portrait, checked by eye in `actor_portrait.png`: the
  actor's head and shoulders in a silver halo, its name on the ribbon. The gizmo on the
  selection shows only while the pointer is over the view. A drag of one of its handles moves or
  turns it, undoably, and Delete removes it. The list's
  filter menu shows unlabelled instances and narrows them by kind; Rename… labels the selection
  and clears the label, undoably, and a click outside its dialog closes it, keeping the selection.
  The selected actor's inherited aspect is overridden, undoably, keeping the selection, and a
  scripted aspect added from the aspects chooser stays through the precinct's save and reload.
- Markers: a marker fixture shows its pin and its area, faint, outlined on hover, and bright when
  selected.
- Paths: with a path selected, Alt+Right chooses its first point, whose gizmo has no ring; Ctrl+click
  adds a point after it and Delete takes that out, each undoably; Escape chooses no point, without
  quitting. The precinct is restored afterwards.
- Labels: the Show menu's Instance labels then shows the path's label above it, checked by eye in
  `instance_labels.png`: the label sits just above the path's pin.
- Marks: the lab's worktable, selected, shows its marks, each named to its right, checked by eye
  in `instance_marks.png`.
- Portals: Connect… on one mine entrance, then Connect to on the other, connects the two, undoably.

Settings start empty, so the panel starts hidden.
"""

import json
from math import pi

from _editor import (
    ASSETS,
    GIZMO,
    INHERITED,
    MOTION,
    NAME,
    SPOT,
    TEXT,
    VISIBILITY,
    WAIT,
    by_name,
    choose,
    expect_checked,
    expect_choice,
    expect_disabled,
    expect_highlight,
    gizmo_handle,
    hidden,
    open_editor,
    overlay_drawn,
    restore,
    retype,
    save,
    scenery_tool,
    undo,
    wait_mode,
)
from _panoply_driver import INSET, PanoplyDriver, button, move_pointer, view_points

BIN = "panoply"
DRIVER = PanoplyDriver
TAGS = ["editor"]
BUTTON_VARIANT = "bevy_feathers::controls::button::ButtonVariant"
WALL_SETTINGS = "panoply_editor::wall_tool::WallToolSettings"
FIXTURE_SETTINGS = "panoply_editor::fixture_tool::FixtureToolSettings"
TIER = "panoply_editor::scenery_pointer::SceneryTier"
SCENERY_SELECTION = "panoply_editor::instance_selection::ScenerySelection"
OUTLINE = "panoply_editor::instance_selection::InstanceOutline"
RECT_OUTLINE = "panoply_editor::rect_tool::RectOutline"
GIZMO_HANDLE = "panoply_editor::instance_gizmo::GizmoHandle"
NAV_MESH = "panoply_nav::mesh::PrecinctNavMesh"
SCENERY_BUTTONS = [
    "PlaceFloor", "PlaceWall", "PlaceFixture", "PlaceActor", "DrawTerrainFx", "SelectInstance",
    "Layers", "RectSelect",
]
FLOOR_BUTTONS = [
    "FloorDraw", "FloorTiles", "FloorTilesQuarter", "FloorTilesHalf", "FloorOctagon",
]
SNAP_BUTTONS = ["SnapNormal", "SnapOffset", "SnapQuarter"]
# The playground precinct under `SPOT`, and one with no file, which the realm's bounds hold.
SPOT_PRECINCT = "scenery/precincts/playground/p001-p002.msgpack"
# The same precinct's entity, simulated while the view is at `SPOT`, so the game builds its
# navigation mesh.
SPOT_PRECINCT_ENTITY = "Precinct:playground:1:2"
EMPTY_SPOT = [160.0, 0.0, 160.0]
EMPTY_PRECINCT = "scenery/precincts/playground/p002-p002.msgpack"
# The realm's precinct index, which saving the precinct with no file lists it in.
PLAYGROUND_INDEX = "scenery/precincts/playground/index.precincts.json"
EMPTY_PRECINCT_ENTITY = "Precinct:playground:2:2"
# Another with no file, for the actor tool: the wall tool gives the first one its asset.
ACTOR_EMPTY_SPOT = [136.0, 0.0, 232.0]
ACTOR_EMPTY_PRECINCT = "scenery/precincts/playground/p002-p003.msgpack"
# Inside the house in the playground's precinct (0, 0), under its upper floor on tier 2.
HOUSE = [53.0, 0.0, 41.0]
# The playground's water current, a marker with a circular area, in its precinct (0, 0).
WATER_CURRENT = [45.5, 0.0, 53.7]
MARKER_OVERLAY = "panoply_editor::marker_overlays::MarkerOverlay"
# The playground's test path, `playground.path.test`, a marker in its precinct (0, 0).
PATH_TEST = [6.25, 0.0, 4.3]
PATH_PRECINCT = "scenery/precincts/playground/p000-p000.msgpack"
# The lab's worktable, `lab.fixture.worktable`, with four `use` marks, in precinct (0, 3).
WORKTABLE = [35.52, 0.0, 225.94]
# The mine entrance `playground.mine.1`, in the precinct under `SPOT`, seen facing -x.
MINE = [67.5, 0.0, 163.0]


def run(driver):
    driver.goto(SPOT, 20.0)
    open_editor(driver, "Scenery")
    driver.caption("palette")
    palette(driver)
    driver.caption("floors")
    floor_tool(driver)
    driver.caption("terrain effects")
    terrain_effect_tool(driver)
    driver.caption("rects")
    rect_tool(driver)
    driver.caption("walls")
    wall_tool(driver)
    driver.caption("fixtures")
    fixture_tool(driver)
    driver.caption("actors")
    driver.click("PlaceActor")
    driver.present("Exemplars/Marcus", timeout=WAIT)
    driver.present("Exemplars/Proto.HumanoidMale")
    driver.absent("Exemplars/CottageWall")
    actor_tool(driver)
    driver.caption("selection")
    select_instance(driver)
    driver.caption("markers")
    markers(driver)
    driver.caption("paths")
    paths(driver)
    driver.caption("marks")
    marks(driver)
    driver.caption("portals")
    connect_portals(driver)
    # Returning to a tool keeps its choice, highlighted (seen in the screenshot: `Selected` is not
    # reflected, so the plan cannot read it).
    driver.click("PlaceWall")
    driver.present("Exemplars/CottageWall")
    expect_choice(driver, "wall", "CottageWall")
    # The row highlights, then scrolls into view after a layout pass.
    driver.frames(10)
    driver.screenshot("scenery_choice_kept")
    driver.exits("Escape")


def palette(driver):
    """Scenery mode's palette starts on Floor and chooses the tool; the buttons that act on a
    selection or an exemplar wait for them."""
    driver.present("SceneryPanel")
    assert scenery_tool(driver) == "PlaceFloor", f"started with {scenery_tool(driver)}"
    driver.click("PlaceWall")
    wait_mode(driver, scenery_tool, "PlaceWall")
    expect_highlight(driver, "PlaceWall", SCENERY_BUTTONS)
    for name in ["SceneryPanel/New", "SceneryPanel/Clone"]:
        expect_disabled(driver, name, True)
    expect_highlight(driver, "SnapNormal", SNAP_BUTTONS)

    # The wall tool lists the walls, after a row that erases, as the exemplars load.
    driver.present("Exemplars/CottageWall", timeout=WAIT)
    driver.present("Exemplars/(erase)")
    # The list is longer than the panel: the filter brings the row into view.
    driver.click("Exemplars/Filter")
    driver.type("CottageWall")
    driver.absent("Exemplars/BasementWall")
    driver.click("Exemplars/CottageWall")
    expect_choice(driver, "wall", "CottageWall")
    driver.screenshot("scenery_panel")
    new_and_clone(driver)
    # The filter box's × empties it, showing every wall again.
    driver.click("Exemplars/ClearFilter")
    driver.present("Exemplars/BasementWall")


def new_and_clone(driver):
    """With a wall chosen, Clone… puts a copy of it into its catalog, chosen, refusing a name in
    use; undo takes it out and chooses the wall again. New… once, extending another wall, to show
    it is wired. Nothing is saved, so the catalog's file is untouched."""
    for name in ["SceneryPanel/New", "SceneryPanel/Clone"]:
        expect_disabled(driver, name, False)
    driver.click("SceneryPanel/Clone")
    # The box starts with the copy's name, selected, checked by eye in `clone_dialog.png`.
    driver.present("TextEntryDialog/Entry")
    driver.frames(2)
    driver.screenshot("clone_dialog")
    retype(driver, "TextEntryDialog/Entry", "BasementWall")
    driver.expect("TextEntryDialog/Hint", TEXT, "Name in use")
    retype(driver, "TextEntryDialog/Entry", "CottageWallCopy")
    expect_disabled(driver, "TextEntryDialog/Ok", False)
    driver.click("TextEntryDialog/Ok")
    driver.absent("TextEntryDialog")
    driver.present("Exemplars/CottageWallCopy", timeout=WAIT)
    expect_choice(driver, "wall", "CottageWallCopy")
    undo(driver)
    driver.absent("Exemplars/CottageWallCopy", timeout=WAIT)
    expect_choice(driver, "wall", "CottageWall")

    # New's dialog asks what the wall extends, then its name, which has the focus.
    driver.click("SceneryPanel/New")
    driver.present("TextEntryDialog/Entry")
    driver.type("PlanWall")
    driver.click("TextEntryDialog/Filter")
    driver.type("BasementWall")
    driver.click("TextEntryDialog/BasementWall")
    driver.screenshot("new_dialog")
    driver.click("TextEntryDialog/Ok")
    expect_choice(driver, "wall", "PlanWall")
    driver.expect("Properties/extends/pick/name", TEXT, "BasementWall")
    undo(driver)
    expect_choice(driver, "wall", "CottageWall")


def floor_tool(driver):
    """The floor tool, over the playground at `SPOT`, whose precinct has no floors: a drag places
    one, which undo takes out. With the drawing shape, a click begins an outline, which Escape
    drops, without quitting. Nothing is saved. Ends on the wall tool."""
    driver.click("PlaceFloor")
    wait_mode(driver, scenery_tool, "PlaceFloor")
    expect_highlight(driver, "FloorTiles", FLOOR_BUTTONS)
    driver.present("Exemplars/(erase)", timeout=WAIT)
    choose(driver, "floor", "Slate")
    driver.goto(SPOT, 20.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)

    def expect_floors(expected):
        def check():
            found = len(by_name(driver, "FloorRegion"))
            return found == expected, lambda: f"{found} floors"

        driver.wait(check, f"{expected} floors", {"seconds": 5})

    base = len(by_name(driver, "FloorRegion"))
    move_pointer(driver, window, scale, middle)
    button(driver, window, "Pressed")
    move_pointer(driver, window, scale, (middle[0] + 150, middle[1] + 100))
    driver.frames(2)
    driver.screenshot("floor_drag")
    button(driver, window, "Released")
    expect_floors(base + 1)
    driver.screenshot("floor_placed")
    undo(driver)
    driver.expect("Toast/ToastText", TEXT, "Undo: Place Slate")
    expect_floors(base)

    driver.click("FloorDraw")
    expect_highlight(driver, "FloorDraw", FLOOR_BUTTONS)
    move_pointer(driver, window, scale, middle)
    button(driver, window, "Pressed")
    button(driver, window, "Released")
    driver.frames(2)
    # With no outline to drop, Escape would quit the game, and the click after it fail.
    driver.key("Escape")
    driver.click("PlaceWall")
    wait_mode(driver, scenery_tool, "PlaceWall")


def terrain_effect_tool(driver):
    """The terrain effect tool, over the playground at `SPOT`: a drag draws a road, which undo takes
    off; Escape drops a drag, without quitting. Nothing is saved. Ends on the wall tool."""
    driver.click("DrawTerrainFx")
    wait_mode(driver, scenery_tool, "DrawTerrainFx")
    driver.present("Exemplars/(erase)", timeout=WAIT)
    choose(driver, "terrain_fx", "Road.Med")
    window, scale, middle, _ = view_points(driver)

    def press_and_drag():
        move_pointer(driver, window, scale, middle)
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, (middle[0] + 150, middle[1] + 100))
        driver.frames(2)

    press_and_drag()
    driver.screenshot("terrain_effect_drag")
    button(driver, window, "Released")
    # The ground is built again in a task.
    driver.frames(20)
    driver.screenshot("terrain_effect_drawn")
    undo(driver)
    driver.expect("Toast/ToastText", TEXT, "Undo: Draw Road.Med")

    press_and_drag()
    # With no drag to drop, Escape would quit the game, and the click after it fail.
    driver.key("Escape")
    button(driver, window, "Released")
    driver.click("PlaceWall")
    wait_mode(driver, scenery_tool, "PlaceWall")


def rect_tool(driver):
    """The rect tool, over the playground at `SPOT`: a drag selects a rect of whole cells, its size
    in the readout; Escape cancels a drag, without quitting, and the rect stays selected. Ends on
    the wall tool."""
    driver.click("RectSelect")
    wait_mode(driver, scenery_tool, "RectSelect")
    expect_highlight(driver, "SnapNormal", SNAP_BUTTONS)
    window, scale, middle, _ = view_points(driver)

    def press_and_drag(to):
        move_pointer(driver, window, scale, middle)
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, to)
        driver.frames(2)

    press_and_drag((middle[0] + 150, middle[1] + 100))
    readout = driver.get("ToolReadout", TEXT)
    button(driver, window, "Released")
    driver.frames(2)
    selected = driver.get_resource(SCENERY_SELECTION)
    rect = selected["rect"]
    assert rect and selected["precinct"] is not None, f"the drag selected {selected}"
    size = [high - low for low, high in zip(rect["min"], rect["max"])]
    assert min(size) >= 2 and all(n % 1 == 0 for n in rect["min"] + size), f"selected {rect}"
    assert readout.endswith(f"  {size[0]:g} × {size[1]:g} m"), f"{rect}, the readout {readout!r}"
    driver.screenshot("rect_selected")

    press_and_drag((middle[0] - 150, middle[1]))
    driver.key("Escape")
    button(driver, window, "Released")
    driver.frames(2)
    kept = driver.get_resource(SCENERY_SELECTION)["rect"]
    assert kept == rect, f"a cancelled drag selected {kept}"

    cutaways(driver, window, scale, middle)
    driver.click("SelectRect")
    driver.click("PlaceWall")
    wait_mode(driver, scenery_tool, "PlaceWall")


def cutaways(driver, window, scale, middle):
    """The rect tool's cutaways: a drag draws one, chosen; a drag inside it moves it; Escape chooses
    none, without quitting, and a click chooses it again; Delete removes it. Undoes it all."""
    driver.click("EditCutaways")
    expect_highlight(driver, "EditCutaways", ["SelectRect", "EditCutaways"])

    def drag(start, end):
        move_pointer(driver, window, scale, start)
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, end)
        driver.frames(2)
        button(driver, window, "Released")
        driver.frames(2)

    def chosen():
        shown = driver.get("RectOutline:Selected", RECT_OUTLINE)["rect"]
        return shown and shown[0]

    def size(rect):
        return [high - low for low, high in zip(rect["min"], rect["max"])]

    drag(middle, (middle[0] + 150, middle[1] + 100))
    drawn = chosen()
    assert drawn and min(size(drawn)) >= 2, f"drew {drawn}"
    driver.screenshot("cutaway_drawn")
    inside = (middle[0] + 75, middle[1] + 50)
    beyond = (inside[0] + 150, inside[1])
    drag(inside, beyond)
    moved = chosen()
    assert moved != drawn and size(moved) == size(drawn), f"moved {drawn} to {moved}"
    driver.key("Escape")
    driver.frames(2)
    assert chosen() is None, f"Escape left {chosen()} chosen"
    drag(beyond, beyond)
    assert chosen() == moved, f"the click chose {chosen()}"
    driver.key("Delete")
    for edit in ["Delete", "Move", "Add"]:
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, f"Undo: {edit} cutaway")


def nav_vertices(driver, precinct=SPOT_PRECINCT_ENTITY):
    """The vertices of the navigation mesh of `precinct`, or `None` while it has none."""
    entities = driver.select(precinct)
    if len(entities) != 1:
        return None
    result = driver.call(
        "world.get_components",
        {"entity": entities[0], "components": [NAV_MESH], "strict": False},
    )
    mesh = result["components"].get(NAV_MESH)
    return mesh and mesh["vertices"]


def wait_nav(driver, passes, expected, precinct=SPOT_PRECINCT_ENTITY):
    driver.wait(
        lambda: (passes(nav_vertices(driver, precinct)), "another mesh, or none"),
        expected,
        WAIT,
    )


def wall_tool(driver):
    """The wall tool, over the playground at `SPOT`: a click places a wall, and a drag a row of
    them, which undo and redo take back and put again; `(erase)` erases one. Save writes the
    precinct (restored afterwards). ] turns the walls to place, . and , step the tier, and Escape
    during a drag cancels it without quitting. Placed into a precinct with no file, a wall is saved
    into a new one (deleted afterwards), listed in the realm's precinct index (restored after).

    The precinct is simulated, so the game builds its navigation mesh with the navigation view
    off; the wall placed rebuilds it, and the precinct put back builds it as it was. The precinct
    with no file gets a mesh too, of its ground alone."""
    driver.goto(SPOT, 20.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    precinct = ASSETS / SPOT_PRECINCT
    original = precinct.read_bytes()
    wait_nav(driver, lambda v: v is not None, "the simulated precinct's navigation mesh")
    built = nav_vertices(driver)

    def count():
        return element_count(driver)

    def expect_count(expected):
        expect_elements(driver, expected)

    def drag(to):
        move_pointer(driver, window, scale, middle)
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, to)
        button(driver, window, "Released")

    base = count()
    right = (middle[0] + 150, middle[1])
    try:
        drag(middle)
        expect_count(base + 1)
        wait_nav(driver, lambda v: v not in (None, built), "the mesh rebuilt around the wall")
        # Hovering over the wall just placed hides it, as a release there would replace it; off
        # it, it shows again.
        driver.frames(2)
        assert len(hidden(driver, "SceneryElement")) == 1, "the wall under the pointer shows"
        move_pointer(driver, window, scale, (middle[0], middle[1] + 200))
        driver.frames(2)
        assert not hidden(driver, "SceneryElement"), "a wall off the pointer is hidden"
        # A drag places a tile a meter, from the press to the pointer, replacing the wall the
        # click placed.
        move_pointer(driver, window, scale, middle)
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, right)
        driver.screenshot("wall_drag")
        readout = driver.get("ToolReadout", TEXT)
        button(driver, window, "Released")
        driver.frames(5)
        placed = count() - base
        assert placed >= 2, f"the drag placed {placed} walls"
        assert readout.endswith(f"  {placed} × 1 m"), f"{placed} walls, the readout {readout!r}"
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, f"Undo: Place {placed} walls")
        expect_count(base + 1)
        undo(driver, redo=True)
        expect_count(base + placed)

        # Escape cancels a drag, and does not quit.
        move_pointer(driver, window, scale, middle)
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, right)
        driver.key("Escape")
        button(driver, window, "Released")
        driver.frames(5)
        assert count() == base + placed, "a cancelled drag placed walls"

        # `(erase)` erases the wall under the pointer.
        choose(driver, "wall", "(erase)")
        drag(middle)
        expect_count(base + placed - 1)
        choose(driver, "wall", "CottageWall")

        save(driver)
        assert precinct.read_bytes() != original, "Save did not write the precinct"
    finally:
        restore(precinct, original)
    # The watcher's reload puts the precinct back as it was, and its mesh.
    expect_count(base)
    wait_nav(driver, lambda v: v == built, "the mesh as it was before the walls")

    # ] turns the walls to place; . and , step the tier, which the tile grid shows.
    driver.key("BracketRight")
    driver.frames(2)
    assert driver.get_resource(WALL_SETTINGS, at="facing") == 1
    driver.click("RotateLeft")
    driver.frames(2)
    assert driver.get_resource(WALL_SETTINGS, at="facing") == 0
    driver.key("Period")
    driver.frames(2)
    assert tier(driver) == 1, f"tier {tier(driver)}"
    move_pointer(driver, window, scale, middle)
    driver.screenshot("wall_tier")
    driver.key("Comma")
    driver.frames(2)
    assert tier(driver) == 0, f"tier {tier(driver)}"
    cut(driver)

    # A precinct with no file gets one when saved, and a line in its realm's index.
    driver.goto(EMPTY_SPOT, 20.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    created = ASSETS / EMPTY_PRECINCT
    assert not created.exists(), f"{created} exists already"
    index = ASSETS / PLAYGROUND_INDEX
    listed = index.read_text()
    assert [2, 2] not in json.loads(listed), f"{index} lists the precinct with no file"
    # Its ground is navigated though it has no file.
    wait_nav(
        driver,
        lambda v: bool(v),
        "a navigation mesh for the precinct with no file",
        EMPTY_PRECINCT_ENTITY,
    )
    base = count()
    try:
        drag(middle)
        expect_count(base + 1)
        save(driver)
        assert created.exists(), "Save did not create the precinct"
        assert [2, 2] in json.loads(index.read_text()), f"Save did not list it in {index}"
    finally:
        created.unlink(missing_ok=True)
        index.write_text(listed)
    driver.goto(SPOT, 20.0)


def cut(driver):
    """Cut hides the scenery from two tiers above the current one up, walls and floors, and
    shows it again when turned off. At the house in the playground's precinct (0, 0), whose upper
    floor is on tier 2. Checked by eye in `cut.png`: the house's ground floor, open above."""
    driver.goto(HOUSE, 20.0, azimuth=0.0)
    before = len(hidden(driver, "SceneryElement")), len(hidden(driver, "FloorRegion"))
    driver.click("SceneryPanel/Cut")
    driver.frames(2)
    driver.expect("SceneryPanel/Cut", BUTTON_VARIANT, "Primary")
    cut_away = len(hidden(driver, "SceneryElement")), len(hidden(driver, "FloorRegion"))
    print(f"hidden before Cut {before}, with it {cut_away}")
    assert cut_away[0] > before[0], f"Cut hid no walls: {cut_away}"
    assert cut_away[1] > before[1], f"Cut hid no floors: {cut_away}"
    driver.screenshot("cut")
    driver.click("SceneryPanel/Cut")
    driver.frames(2)
    driver.expect("SceneryPanel/Cut", BUTTON_VARIANT, "Normal")
    after = len(hidden(driver, "SceneryElement")), len(hidden(driver, "FloorRegion"))
    assert after == before, f"hidden after Cut {after}, before {before}"


def element_count(driver):
    """The scenery elements in the precincts, not counting a tool's preview."""
    return len(by_name(driver, "SceneryElement"))


def expect_elements(driver, expected):
    def check():
        found = element_count(driver)
        return found == expected, lambda: f"{found} scenery elements"

    driver.wait(check, f"{expected} scenery elements", {"seconds": 5})


def tier(driver):
    value = driver.get_resource(TIER)
    return value[0] if isinstance(value, list) else value


def fixture_tool(driver):
    """The fixture tool, over the playground at `SPOT`: a click places the chosen fixture, which
    undo and redo take back and put again. A drag turns it toward the pointer, on a dial with the
    facing beside the pointer; the dial shows again on the next drag. Escape cancels a drag, ]
    turns the fixtures to place, and Save writes the precinct (restored afterwards)."""
    driver.click("PlaceFixture")
    wait_mode(driver, scenery_tool, "PlaceFixture")
    driver.absent("ToolOptions")
    driver.present("Exemplars/FlowerPot", timeout=WAIT)
    choose(driver, "fixture", "FlowerPot")
    driver.goto(SPOT, 20.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    right = (middle[0] + 150, middle[1])
    precinct = ASSETS / SPOT_PRECINCT
    original = precinct.read_bytes()

    def dial_shown():
        return overlay_drawn(driver, "FacingDial")

    def press_and_drag(to):
        move_pointer(driver, window, scale, middle)
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, to)
        driver.frames(3)

    base = element_count(driver)
    try:
        # A press shows the dial, a sign that a drag would turn the fixture; a click places it.
        press_and_drag(middle)
        assert dial_shown(), "no dial on the press"
        button(driver, window, "Released")
        expect_elements(driver, base + 1)
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Place FlowerPot")
        expect_elements(driver, base)
        undo(driver, redo=True)
        expect_elements(driver, base + 1)

        # Dragged to the right of the view, which looks north, the fixture faces east.
        press_and_drag(right)
        assert dial_shown(), "no dial while dragging"
        driver.expect("FacingReadout", TEXT, "270°")
        driver.screenshot("fixture_drag")
        button(driver, window, "Released")
        expect_elements(driver, base + 2)
        assert not dial_shown(), "the dial stays after the drag"

        # The dial shows again on the next drag, which Escape cancels without quitting.
        press_and_drag(right)
        assert dial_shown(), "no dial on the second drag"
        driver.key("Escape")
        button(driver, window, "Released")
        driver.frames(5)
        assert element_count(driver) == base + 2, "a cancelled drag placed a fixture"

        save(driver)
        assert precinct.read_bytes() != original, "Save did not write the precinct"
    finally:
        restore(precinct, original)
    expect_elements(driver, base)

    # ] turns the fixtures to place a quarter turn right.
    driver.key("BracketRight")
    driver.frames(2)
    facing = driver.get_resource(FIXTURE_SETTINGS, at="facing")
    assert facing == 270.0, f"facing {facing}"


def actor_tool(driver):
    """The actor tool, over the playground at `SPOT`: hovering shows the chosen actor and its
    footprint; a drag turns it toward the pointer and places it, an actor that stands on the
    ground, which undo and redo take back and put again. Save writes the precinct (restored
    afterwards). One click places an actor as the first edit of a precinct with no file, whose new
    file is deleted afterwards."""
    choose(driver, "actor", "Marcus")
    driver.goto(SPOT, 20.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    right = (middle[0] + 150, middle[1])
    precinct = ASSETS / SPOT_PRECINCT
    original = precinct.read_bytes()

    def marcuses(with_=()):
        return len(by_name(driver, "Actor:Marcus", with_=with_))

    def expect_marcuses(expected, with_=()):
        def check():
            found = marcuses(with_)
            return found == expected, lambda: f"{found} Marcuses"

        driver.wait(check, f"{expected} Marcuses", {"seconds": 5})

    base = marcuses()
    standing = marcuses([MOTION])
    try:
        move_pointer(driver, window, scale, middle)
        driver.frames(3)
        assert overlay_drawn(driver, "ActorFootprint"), "no footprint on hover"
        driver.present("ActorPreview", timeout=WAIT)
        assert driver.get("ActorPreview", INHERITED), "no preview on hover"
        button(driver, window, "Pressed")
        move_pointer(driver, window, scale, right)
        driver.frames(3)
        assert overlay_drawn(driver, "FacingDial"), "no dial while dragging"
        driver.expect("FacingReadout", TEXT, "270°")
        # The preview turns with the drag, before the release places the actor.
        facing = driver.get("ActorPreview", MOTION)["facing"]
        assert abs(facing - 4.712389) < 1e-3, f"preview facing {facing}"
        driver.screenshot("actor_drag")
        button(driver, window, "Released")
        expect_marcuses(base + 1)
        # It gets physics: the ground under it is found.
        expect_marcuses(standing + 1, [MOTION])
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Place Marcus")
        expect_marcuses(base)
        undo(driver, redo=True)
        expect_marcuses(base + 1)

        save(driver)
        assert precinct.read_bytes() != original, "Save did not write the precinct"
    finally:
        restore(precinct, original)
    expect_marcuses(base)

    # Saved, or a later save would write it.
    driver.goto(ACTOR_EMPTY_SPOT, 20.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    created = ASSETS / ACTOR_EMPTY_PRECINCT
    assert not created.exists(), f"{created} exists already"
    index = ASSETS / PLAYGROUND_INDEX
    listed = index.read_text()
    base = marcuses()
    try:
        move_pointer(driver, window, scale, middle)
        driver.frames(3)
        button(driver, window, "Pressed")
        driver.frames(3)
        button(driver, window, "Released")
        expect_marcuses(base + 1)
        save(driver)
    finally:
        created.unlink(missing_ok=True)
        index.write_text(listed)
    driver.goto(SPOT, 20.0)
    driver.click("Exemplars/ClearFilter")


def select_instance(driver):
    """Selection mode, over the playground at `SPOT`: hovering a fixture outlines it and a click
    selects it, its pane showing it has no name; the fixture, a pitcher, has no collider, so it is
    picked by its mesh. An actor is selected by a click too, by its capsule. The list's filter menu
    shows unlabelled instances, the pitcher among them, and narrows them by kind to actors, where
    the actor is chosen, then renamed through Rename…, whose box starts with the name; a click
    outside the dialog closes it and keeps the selection, and undo takes the rename back.
    A scripted aspect added to the actor is saved and reloaded. The precinct is restored
    afterwards."""
    driver.click("PlaceFixture")
    wait_mode(driver, scenery_tool, "PlaceFixture")
    choose(driver, "fixture", "WhitePitcher")
    driver.goto(SPOT, 20.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    below = (middle[0], middle[1] + 100)
    precinct = ASSETS / SPOT_PRECINCT
    original = precinct.read_bytes()

    def click_at(point):
        move_pointer(driver, window, scale, point)
        button(driver, window, "Pressed")
        button(driver, window, "Released")

    def selected():
        return driver.get_resource(SCENERY_SELECTION)

    try:
        # A pitcher in the middle of the view, and an actor below it, along the strip of open
        # ground between the trees and the water: among the trees, the actor would stand on the
        # canopy, over the ground the click placed it on.
        base = element_count(driver)
        click_at(middle)
        expect_elements(driver, base + 1)
        driver.click("PlaceActor")
        choose(driver, "actor", "Marcus")
        click_at(below)

        driver.click("SelectInstance")
        wait_mode(driver, scenery_tool, "SelectInstance")
        move_pointer(driver, window, scale, middle)
        assert driver.get("InstanceOutline:Hovered", OUTLINE)["polygons"], "no outline on hover"
        click_at(middle)
        assert selected()["instance"] is not None, "the click selected nothing"
        driver.expect("InstanceLabel", TEXT, "none")
        driver.expect("InstancePrecinct", TEXT, "playground (1, 2)")
        driver.screenshot("instance_selected")

        # The gizmo shows only while the pointer is over the view: over the panel, left of the
        # view, it hides, and it comes back with the pointer.
        def gizmo_shown():
            return driver.get("GizmoHandle:Ring", GIZMO_HANDLE)["shown"]

        move_pointer(driver, window, scale, (driver.get_resource(INSET)["left"] / 2, middle[1]))
        assert not gizmo_shown(), "the gizmo shows with the pointer over the panel"
        move_pointer(driver, window, scale, middle)
        assert gizmo_shown(), "the gizmo is hidden with the pointer over the view"

        # The gizmo: right of the pitcher, the pointer meets one of its handles, and a drag of it
        # moves or turns the pitcher, as one edit. Delete removes the pitcher, leaving nothing
        # selected, and undo puts it back.
        point, handle = gizmo_handle(driver, window, scale, middle, (8, 0))
        verb = "Turn" if handle == "Ring" else "Move"
        button(driver, window, "Pressed")
        assert driver.get_resource(GIZMO)["held"] == handle, f"the press did not take {handle}"
        move_pointer(driver, window, scale, (point[0] + 60, point[1] - 60))
        driver.screenshot("gizmo_drag")
        readout = driver.get("ToolReadout", TEXT)
        assert readout.startswith("x "), f"no coordinates during the drag: {readout!r}"
        button(driver, window, "Released")
        assert selected()["instance"] is not None, "the drag changed the selection"
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, f"Undo: {verb} WhitePitcher")
        driver.key("Delete")
        expect_elements(driver, base)
        assert selected()["instance"] is None, "the deleted pitcher is still selected"
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Delete WhitePitcher")
        expect_elements(driver, base + 1)

        # The actor is outlined on hover once it stands there with its collider, and a click
        # selects it.
        move_pointer(driver, window, scale, below)

        def actor_hovered():
            polygons = driver.get("InstanceOutline:Hovered", OUTLINE)["polygons"]
            return bool(polygons), lambda: "no outline"

        driver.wait(actor_hovered, "the actor outlined on hover", {"seconds": 5})
        click_at(below)
        clicked = selected()["instance"]
        driver.screenshot("actor_selected")

        # The Show menu's Portraits frames the selected actor in the top right corner, once drawn,
        # and takes it away again.
        driver.click("Show")
        driver.click("Portraits")
        expect_checked(driver, "Portraits", True)
        driver.expect("SelectedPortrait", VISIBILITY, "Inherited", timeout=WAIT)
        driver.screenshot("actor_portrait")
        driver.click("Portraits")
        expect_checked(driver, "Portraits", False)
        driver.absent("SelectedPortrait")
        # Focus elsewhere closes the menu.
        driver.click("Exemplars/Filter")
        driver.expect("Portraits", INHERITED, False)

        # The list holds labelled instances only, until the filter menu's Labeled is turned off;
        # then it holds every instance, the pitcher, which has no key, among them, by exemplar
        # and place.
        def unlabelled(prefix):
            return [r for r in by_name(driver, prefix) if ", " in r["components"][NAME]]

        assert not unlabelled("Marcus"), "an unlabelled actor listed with Labeled on"
        driver.click("Exemplars/InstanceFilter")
        expect_checked(driver, "Exemplars/Labeled", True)
        driver.click("Exemplars/Labeled")
        expect_checked(driver, "Exemplars/Labeled", False)
        driver.screenshot("instance_filter")
        pitchers = unlabelled("WhitePitcher")
        assert pitchers, "no pitcher in the list with Labeled off"
        driver.click(f"Exemplars/{pitchers[-1]['components'][NAME]}")
        driver.wait(
            lambda: (selected()["instance"] not in (None, clicked), lambda: str(selected())),
            "the pitcher chosen in the list",
            {"seconds": 5},
        )

        # Wall and Fixture off narrow the list to actors; choosing the actor there selects the one
        # the click did.
        driver.click("Exemplars/InstanceFilter")
        expect_checked(driver, "Exemplars/Actor", True)
        driver.click("Exemplars/Wall")
        driver.click("Exemplars/Fixture")
        expect_checked(driver, "Exemplars/Fixture", False)
        driver.absent(f"Exemplars/{pitchers[-1]['components'][NAME]}")
        rows = unlabelled("Marcus")
        assert rows, "no actor in the list"
        row = rows[-1]["components"][NAME]
        driver.click(f"Exemplars/{row}")
        driver.expect("InstanceLabel", TEXT, "none")
        actor = selected()["instance"]
        assert actor == clicked, f"the click selected {clicked}, the list {actor}"

        # Back to the filter's defaults, which leave the actor out again.
        driver.click("Exemplars/InstanceFilter")
        driver.click("Exemplars/Wall")
        driver.click("Exemplars/Fixture")
        driver.click("Exemplars/Labeled")
        expect_checked(driver, "Exemplars/Labeled", True)
        driver.absent(f"Exemplars/{row}")
        # Focus elsewhere closes the menu, whose popup hangs over the pane's Rename….
        driver.click("Exemplars/Filter")
        driver.expect("Exemplars/Labeled", INHERITED, False)

        # A click outside the dialog closes it, and the press does not reach the view.
        driver.click("RenameInstance")
        driver.present("TextEntryDialog")
        click_at(middle)
        driver.absent("TextEntryDialog")
        assert selected()["instance"] == actor, "a click outside the dialog changed the selection"

        # A label replaces the row, and the dialog's × clears it again.
        driver.click("RenameInstance")
        driver.present("TextEntryDialog")
        retype(driver, "TextEntryDialog/Entry", "plan-guard")
        driver.click("TextEntryDialog/Ok")
        driver.expect("InstanceLabel", TEXT, "plan-guard")
        driver.present("Exemplars/plan-guard")
        driver.click("RenameInstance")
        driver.present("TextEntryDialog")
        driver.click("TextEntryDialog/Clear")
        driver.click("TextEntryDialog/Ok")
        driver.expect("InstanceLabel", TEXT, "none")
        driver.absent("Exemplars/plan-guard")
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Clear label plan-guard")
        driver.expect("InstanceLabel", TEXT, "plan-guard")
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Label plan-guard")
        save(driver)

        # The actor's pane shows the aspects it inherits; the pencil overrides CollisionSize,
        # copying it into the actor's entry, which marks the precinct unsaved and spawns the
        # actor again, still selected. Undo puts the inherited one back.
        expect_disabled(driver, "Save", True)
        driver.click("Properties/CollisionSize/header/override")
        driver.present("Properties/CollisionSize/header/remove", timeout=WAIT)
        expect_disabled(driver, "Save", False)
        driver.screenshot("instance_override")
        driver.wait(
            lambda: (selected()["instance"] is not None, lambda: str(selected())),
            "the overridden actor selected again",
            {"seconds": 5},
        )
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Override Marcus.CollisionSize")
        driver.present("Properties/CollisionSize/header/override", timeout=WAIT)

        # The aspects chooser offers the actor a scripted aspect, Combatant, which the precinct
        # keeps through its save's reload, its module loaded with it.
        driver.click("PaneHeader/aspects")
        driver.click("AspectChooser/Combatant")
        driver.click("AspectChooser/Save")
        driver.present("Properties/Combatant/header/remove", timeout=WAIT)
        save(driver)
        assert b"scripts::combatant::Combatant" in precinct.read_bytes(), "Combatant not saved"
        driver.present("Properties/Combatant/header/remove", timeout=WAIT)
        driver.screenshot("instance_scripted")
    finally:
        restore(precinct, original)
    expect_elements(driver, base)


def markers(driver):
    """Selection mode, at the playground's water current: its pin and its area are drawn, faint;
    hovering it outlines its collider around the pin, and a click selects it, drawing it bright.
    Checked by eye in `markers.png`: the ring reads against the pin."""
    driver.goto(WATER_CURRENT, 8.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    driver.present("MarkerAreaOutline", timeout=WAIT)
    driver.present("MarkerPin")

    def bright():
        rows = by_name(driver, "MarkerOverlay", [MARKER_OVERLAY])
        return [row for row in rows if row["components"][MARKER_OVERLAY]["bright"]]

    assert not bright(), "a marker is bright with nothing selected"
    move_pointer(driver, window, scale, middle)
    driver.frames(3)
    assert driver.get("InstanceOutline:Hovered", OUTLINE)["polygons"], "no outline on hover"
    driver.screenshot("markers")
    button(driver, window, "Pressed")
    button(driver, window, "Released")
    driver.frames(2)
    assert len(bright()) == 1, "the selected marker is not bright"


def paths(driver):
    """Selection mode, at the playground's test path: chosen in the list by its label, since
    pillars stand around it in the view, and Alt+Right chooses its first point, the gizmo moving to
    it without its ring. Ctrl+click on the ground beside it adds a
    point after it, chosen; Delete takes that out, choosing the first again; undo takes back each.
    Escape then chooses no point, and does not quit. Saved, and the precinct restored afterwards."""
    driver.goto(PATH_TEST, 10.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    precinct = ASSETS / PATH_PRECINCT
    original = precinct.read_bytes()
    name = "playground.path.test"

    def click_at(point):
        move_pointer(driver, window, scale, point)
        button(driver, window, "Pressed")
        button(driver, window, "Released")

    def part():
        return driver.get_resource(SCENERY_SELECTION)["part"]

    def shown(handle):
        return driver.get(f"GizmoHandle:{handle}", GIZMO_HANDLE)["shown"]

    try:
        driver.click(f"Exemplars/{name}")
        driver.expect("InstanceLabel", TEXT, name)
        assert part() is None, f"a part chosen on selecting: {part()}"
        move_pointer(driver, window, scale, middle)
        driver.press("AltLeft")
        driver.key("ArrowRight")
        driver.release("AltLeft")
        driver.frames(2)
        assert part() == {"PathPoint": 0}, f"Alt+Right chose {part()}"
        assert shown("AxisX") and not shown("Ring"), "the point's gizmo is not arrows alone"
        driver.screenshot("path_point")

        # Ctrl+click on the ground right of the fixture: a point after the first, chosen.
        driver.press("ControlLeft")
        click_at((middle[0] + 80, middle[1]))
        driver.release("ControlLeft")
        driver.frames(2)
        assert part() == {"PathPoint": 1}, f"Ctrl+click chose {part()}"
        driver.key("Delete")
        driver.frames(2)
        assert part() == {"PathPoint": 0}, f"Delete left {part()} chosen"
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, f"Undo: Delete point 2 of {name}")
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, f"Undo: Add point 2 to {name}")

        driver.key("Escape")
        driver.frames(2)
        assert part() is None, f"Escape left {part()} chosen"

        # The Show menu's Instance labels shows the path's label above it, and takes it away.
        driver.click("Show")
        driver.click("Instance labels")
        expect_checked(driver, "Instance labels", True)
        driver.expect(f"ShownLabel:{name}", VISIBILITY, "Inherited", timeout=WAIT)
        driver.screenshot("instance_labels")
        driver.click("Instance labels")
        driver.absent(f"ShownLabel:{name}")
        # Focus elsewhere closes the menu.
        driver.click("Exemplars/Filter")
        driver.expect("Instance labels", INHERITED, False)
        save(driver)
    finally:
        restore(precinct, original)


def connect_portals(driver):
    """Selection mode, at the playground's mine entrances, a pair in one precinct: the first's
    Connect… makes it wait, and the second's then connects the two, which undo takes back. Saved,
    and the precinct restored afterwards."""
    driver.goto(MINE, 11.0, azimuth=3 * pi / 2)
    window, scale, middle, _ = view_points(driver)
    precinct = ASSETS / SPOT_PRECINCT
    original = precinct.read_bytes()
    first, second = "playground.mine.1", "playground.mine.2"
    try:
        # A click in the view selects its precinct, whose instances the list shows.
        move_pointer(driver, window, scale, middle)
        button(driver, window, "Pressed")
        button(driver, window, "Released")
        driver.present(f"Exemplars/{first}", timeout=WAIT)
        driver.click(f"Exemplars/{first}")
        driver.expect("InstanceLabel", TEXT, first)
        driver.expect("ConnectPortal/name", TEXT, "Connect…")
        driver.click("ConnectPortal")
        driver.present("PendingPortal")
        driver.click(f"Exemplars/{second}")
        driver.expect("ConnectPortal/name", TEXT, f"Connect to {first}")
        driver.screenshot("connect_portal")
        driver.click("ConnectPortal")
        driver.expect("Toast/ToastText", TEXT, f"Connected {first} to {second}")
        driver.expect("ConnectPortal/name", TEXT, "Connect…")
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, f"Undo: Connect {first} to {second}")
        save(driver)
    finally:
        restore(precinct, original)


def marks(driver):
    """Selection mode, at the lab's worktable: selected in the list, its marks are drawn, each
    named to its right. Checked by eye in `instance_marks.png`: a sphere at each mark, its name
    just right of it."""
    driver.goto(WORKTABLE, 6.0, azimuth=0.0)
    window, scale, middle, _ = view_points(driver)
    name = "lab.fixture.worktable"
    # A click in the view selects its precinct, whose instances the list shows.
    move_pointer(driver, window, scale, middle)
    button(driver, window, "Pressed")
    button(driver, window, "Released")
    driver.present(f"Exemplars/{name}", timeout=WAIT)
    driver.click(f"Exemplars/{name}")
    driver.expect("InstanceLabel", TEXT, name)
    for index in range(4):
        driver.expect(f"ShownMark:use:{index}", VISIBILITY, "Inherited", timeout=WAIT)
    driver.screenshot("instance_marks")
