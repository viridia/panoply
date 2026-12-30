"""The editor's terrain mode, over the playground.

    bevy-remote-driver plans/terrain.py

- Palette: terrain mode starts on Raise, and its buttons choose the tool, kept through play.
- Rotation: the rotate buttons wait for a selected parcel. Turning a contour is in `realm.py`,
  in the realm it creates, since an edit to the playground's would have to be saved.
- Contour list: the caption names the selected parcel's contour, its thumbnail is outlined, and
  every thumbnail renders (`contour_list.png` shows whether they read). Choosing a contour is in
  `realm.py`, as turning one is.
- Flora: a drag over the selected parcel draws shrubs, which Save writes to the contours file, and
  one undo takes back whole; Escape takes back a drag without quitting (`flora_drawn.png`).
- Widest zoom: with more parcels in view than the cache's size, each is loaded once.

Settings start empty, so the panel starts hidden.
"""

from _editor import (
    ASSETS,
    SELECTION,
    SPOT,
    SPOT_PARCEL,
    TEXT,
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
ITEM = "panoply_editor::contour_chooser::ContourItem"
THEME_BORDER = "bevy_feathers::theme::ThemeBorderColor"
# The camera distance at the editor's widest zoom (`zoom.rs`), and `ParcelCache`'s size.
WIDEST = 88.0
CACHE_SIZE = 128
TOOL_BUTTONS = [
    "RaiseDraw", "LowerDraw", "FlattenDraw", "RaiseRect", "LowerRect", "FlattenRect",
    "DrawTrees", "DrawShrubs", "DrawHerbs", "EraseFlora", "RotateCcw", "RotateCw",
]


def run(driver):
    driver.goto(SPOT, 20.0)
    open_editor(driver, "Terrain")
    expect_highlight(driver, "TerrainMode")
    driver.present("TerrainPanel")
    assert terrain_tool(driver) == "RaiseDraw", f"started with {terrain_tool(driver)}"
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
    """More parcels in view than the parcel cache's size are each loaded once."""
    driver.goto([128.0, 0.0, 128.0], WIDEST)
    parcels = [
        (parcel["x"], parcel["z"])
        for parcel in driver.readiness()["parcels"]
        if parcel["realm"] == "playground"
    ]
    assert len(parcels) > CACHE_SIZE, f"only {len(parcels)} parcels, too few to test the cache"
    assert len(parcels) == len(set(parcels)), (
        f"{len(parcels)} parcels loaded in {len(set(parcels))} places"
    )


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
