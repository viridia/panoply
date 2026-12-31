"""The editor's terrain mode, over the playground.

    bevy-remote-driver plans/terrain.py

- Palette: terrain mode starts on Select, and its buttons choose the tool, kept through play.
- Rotation: the rotate buttons wait for a selected parcel. Turning a contour is in `realm.py`,
  in the realm it creates, since an edit to the playground's would have to be saved.
- Contour list: the caption names the selected parcel's contour, its thumbnail is outlined, and
  every thumbnail renders (`contour_list.png` shows whether they read). Choosing a contour is in
  `realm.py`, as turning one is.
- Flora: a drag over the selected parcel draws shrubs, which Save writes to the contours file, and
  one undo takes back whole; Escape takes back a drag without quitting (`flora_drawn.png`).
- Biomes: a click in the list chooses the biome brush, whose drag Save writes to the realm's map and
  one undo takes back whole, without selecting a parcel (`biome_painted.png`); Alt and a click takes
  the biome there.
- Widest zoom: with more parcels in view than the cache's size, each is loaded once; far parcels
  show around them and none in their place (`widest_zoom.png`), and none are left at game zoom.
- Planning view: farther out, no detailed parcel shows, precincts show as blocks
  (`planning_view.png`), and the tools find nothing under the pointer.

Settings start empty, so the panel starts hidden.
"""

import math

from _editor import (
    ASSETS,
    NAME,
    SELECTION,
    SPOT,
    SPOT_PARCEL,
    TEXT,
    VISIBILITY,
    WAIT,
    by_name,
    editor_mode,
    expect_disabled,
    expect_highlight,
    game_mode,
    open_editor,
    overlay_drawn,
    restore,
    save,
    terrain_tool,
    undo,
    wait_mode,
)
from _panoply_driver import PanoplyDriver, button, move_pointer, view_points

BIN = "panoply"
DRIVER = PanoplyDriver
TAGS = ["editor"]
CONTOURS = ASSETS / "terrain/terrain.contours"
MAP = ASSETS / "terrain/maps/playground.terrain"
BRUSH = "panoply_editor::biome_tool::BiomeBrushSettings"
ITEM = "panoply_editor::contour_chooser::ContourItem"
THEME_BORDER = "bevy_feathers::theme::ThemeBorderColor"
# The camera distances at the widest zoom that draws detail and at the planning view's widest
# (`zoom.rs`), and `ParcelCache`'s size.
WIDEST = 88.0
PLANNING = 352.0
CACHE_SIZE = 128
TOOL_BUTTONS = [
    "SelectTool",
    "RaiseDraw", "LowerDraw", "FlattenDraw", "RaiseRect", "LowerRect", "FlattenRect",
    "DrawTrees", "DrawShrubs", "DrawHerbs", "EraseFlora", "RotateCcw", "RotateCw",
]


def run(driver):
    driver.goto(SPOT, 20.0)
    open_editor(driver, "Terrain")
    expect_highlight(driver, "TerrainMode")
    driver.present("TerrainPanel")
    assert terrain_tool(driver) == "Select", f"started with {terrain_tool(driver)}"
    driver.click("DrawShrubs")
    wait_mode(driver, terrain_tool, "DrawShrubs")
    expect_highlight(driver, "DrawShrubs", TOOL_BUTTONS)
    driver.screenshot("terrain_panel")

    # The rotate buttons wait for a selected parcel, which the plan selects through the setting.
    expect_disabled(driver, "RotateCw", True)
    driver.expect("ContourCaption", TEXT, "No parcel selected")
    driver.set_resource(SELECTION, {"realm": "playground", "parcel": SPOT_PARCEL})
    expect_disabled(driver, "RotateCw", False)
    contour_list(driver)
    draw_flora(driver)
    paint_biome(driver)
    driver.click("DrawShrubs")
    wait_mode(driver, terrain_tool, "DrawShrubs")

    # Play and back keeps the mode and its tool.
    driver.click("PlayMode")
    wait_mode(driver, game_mode, "Play")
    driver.key("F2")
    wait_mode(driver, game_mode, "Edit")
    assert editor_mode(driver) == "Terrain", f"F2 returned to {editor_mode(driver)}"
    wait_mode(driver, terrain_tool, "DrawShrubs")
    widest_zoom(driver)
    driver.exits("Escape")


def widest_zoom(driver):
    """More parcels in view than the parcel cache's size are each loaded once, and far parcels fill
    the rest of the view."""
    middle = [128.0, 0.0, 128.0]
    # Diagonally and without the panel, since the loaded square fills any narrower view.
    driver.key("KeyT")
    driver.frames(10)
    driver.goto(middle, WIDEST, math.pi / 4)
    survey = [
        parcel for parcel in driver.readiness()["parcels"] if parcel["realm"] == "playground"
    ]
    parcels = [(parcel["x"], parcel["z"]) for parcel in survey]
    assert len(parcels) > CACHE_SIZE, f"only {len(parcels)} parcels, too few to test the cache"
    assert len(parcels) == len(set(parcels)), (
        f"{len(parcels)} parcels loaded in {len(set(parcels))} places"
    )

    far, covered = far_parcels(driver, hidden=False), far_parcels(driver, hidden=True)
    assert far, "no far parcels at the widest zoom"
    # A detailed parcel shows only within the square loaded about the viewpoint, so the simulated
    # precincts' parcels are in it too.
    assert covered <= set(parcels), f"far parcels hidden with nothing there: {covered - set(parcels)}"
    assert not far & set(parcels), f"both layers show at {far & set(parcels)}"
    # 65 m ahead, near the top of the view and past the camera's far plane.
    ahead = (10, 10)
    shown = {(parcel["x"], parcel["z"]) for parcel in survey if parcel["shown"]}
    assert ahead in shown, f"the ground at the top of the view, {ahead}, is hidden"
    driver.screenshot("widest_zoom")
    planning_view(driver, middle)

    driver.goto(middle, 11.0)
    left = far_parcels(driver, hidden=False) | far_parcels(driver, hidden=True)
    assert not left, f"{len(left)} far parcels at game zoom"
    for name in ("PrecinctBlocks:", "PlanningGrid"):
        assert not by_name(driver, name), f"{name} left at game zoom"


def planning_view(driver, middle):
    """Farther out than the detail goes, only the far layer, the precincts' blocks and their lines
    show, and the tools find nothing under the pointer."""
    window, scale, center, _ = view_points(driver)
    driver.goto(middle, PLANNING, math.pi / 4)
    shown = [parcel for parcel in driver.readiness()["parcels"] if parcel["shown"]]
    assert not shown, f"{len(shown)} detailed parcels show in the planning view"
    assert far_parcels(driver, hidden=False), "no far parcels in the planning view"
    assert not far_parcels(driver, hidden=True), "far parcels hidden in the planning view"
    assert overlay_drawn(driver, "PrecinctBlocks:playground:"), "no precinct has blocks"
    assert overlay_drawn(driver, "PlanningGrid"), "no precinct lines"

    # The shrub tool is still chosen, and showed its cursor in `draw_flora`.
    move_pointer(driver, window, scale, center)
    assert not overlay_drawn(driver, "TerrainCursor"), "a tool's cursor in the planning view"
    driver.screenshot("planning_view")


def far_parcels(driver, hidden):
    """The coordinates of the far parcels that are hidden, or of those that are not."""
    rows = by_name(driver, "FarParcel:", [VISIBILITY])
    return {
        tuple(int(part) for part in row["components"][NAME].split(":")[-2:])
        for row in rows
        if (row["components"][VISIBILITY] == "Hidden") == hidden
    }


def contour_list(driver):
    """The selected parcel's contour is named and outlined, and every thumbnail renders."""
    caption = driver.get("ContourCaption", TEXT)
    assert caption.startswith("Contour "), f"the caption reads {caption!r}"
    contour = caption.split()[1].rstrip(",")
    driver.get(f"Contour{contour}", THEME_BORDER)

    def check():
        rows = by_name(driver, "Contour", [ITEM])
        items = [row["components"][ITEM] for row in rows if ITEM in row["components"]]
        waiting = [item["contour"] for item in items if not item["rendered"]]
        return bool(items) and not waiting, f"{len(waiting)} of {len(items)} not rendered"

    driver.wait(check, "every thumbnail rendered", timeout=WAIT)
    driver.screenshot("contour_list")


def draw_flora(driver):
    """A drag from the middle of the view, which is on the selected parcel, with the shrub tool.
    The contours file goes back however the checks end."""
    window, scale, middle, _ = view_points(driver)
    original = CONTOURS.read_bytes()

    def press_and_drag():
        move_pointer(driver, window, scale, middle)
        assert overlay_drawn(driver, "TerrainCursor"), "no cursor over the selected parcel"
        button(driver, window, "Pressed")
        for step in range(1, 5):
            move_pointer(driver, window, scale, (middle[0], middle[1] + 25 * step))

    try:
        # Escape takes back a drag, and does not quit.
        press_and_drag()
        driver.key("Escape")
        driver.expect("Toast/ToastText", TEXT, "Undo: Draw shrubs")
        button(driver, window, "Released")

        press_and_drag()
        button(driver, window, "Released")
        driver.frames(10)
        driver.screenshot("flora_drawn")
        save(driver)
        assert CONTOURS.read_bytes() != original, "Save did not write the contours"
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Draw shrubs")
        save(driver)
        assert CONTOURS.read_bytes() == original, "one undo did not take back the drag"
    finally:
        restore(CONTOURS, original)


def paint_biome(driver):
    """A drag across the view with the biome brush. The realm's map goes back however the checks
    end."""
    window, scale, middle, _ = view_points(driver)
    original = MAP.read_bytes()
    selected = driver.get_resource(SELECTION)
    driver.click("Biomes/arctic")
    wait_mode(driver, terrain_tool, "PaintBiomes")
    try:
        move_pointer(driver, window, scale, middle)
        assert overlay_drawn(driver, "BiomeBrushCursor"), "no cursor over the ground"
        assert overlay_drawn(driver, "BiomeDots:meadow"), "no dots on the meadow"
        button(driver, window, "Pressed")
        for step in range(1, 5):
            move_pointer(driver, window, scale, (middle[0] + 60 * step, middle[1]))
        button(driver, window, "Released")
        driver.frames(30)
        driver.screenshot("biome_painted")
        assert driver.get_resource(SELECTION) == selected, "painting selected a parcel"
        save(driver)
        assert MAP.read_bytes() != original, "Save did not write the map"
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Paint biome")
        save(driver)
        assert MAP.read_bytes() == original, "one undo did not take back the drag"

        move_pointer(driver, window, scale, middle)
        driver.press("AltLeft")
        driver.frames(3)
        button(driver, window, "Pressed")
        button(driver, window, "Released")
        driver.release("AltLeft")
        picked = driver.get_resource(BRUSH, at="biome")
        assert picked == "meadow", f"Alt and a click took {picked}"
    finally:
        restore(MAP, original)
