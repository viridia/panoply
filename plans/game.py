"""The game: cheap checks across it, in one launch, and a glance at each editor mode.

    bevy-remote-driver plans/game.py

- Time: a frame catches up at most four fixed steps.
- Camera: the arrows move, strafe and turn the view, which the editor's saved view tracks, and
  = and - zoom it.
- Scenery: playground precincts spawn tiers, floor regions (with outlines) and scenery models.
  Screenshots at a scenery element (walls, and the road from terrain effects) and at the origin
  (the tiered dungeon floors of precinct 0,0).
- Editor: T shows the editor panel beside the view, starting on Realm. Each mode's button
  chooses it, highlighted, its panel shown, in a screenshot each; F2 switches to play and back to
  the mode last chosen, and T hides the panel again. Each area's own checks are in its plan,
  tagged `editor`: `scenery.py`, `properties.py`, `terrain.py`, `realm.py`.
- Parcels: those outside the view are hidden, and so are their ground meshes, but stay cached;
  once `goto` returns, the readiness survey shows nothing pending.
- Actors: after those moves, which evict the ground under the actors at the start, none is falling.
- Screens: in play, with the system menu open, the goal lab's wander actor stops where it walked
  and stands, its route held, and walks on once the menu closes (`GameScreen`).
- Character menu: in play, K opens it on Skills, a click shows Quests in its place
  (`character_menu_tabs`), and I shows the inventory (`character_menu`); the carried note's Read
  opens the reader in its place, on parchment (`reader`), and Escape returns to the menu, the
  note's description showing under the pointer. The carried book's Read opens it as a codex, its
  chapter filling more than a spread (`codex`), and the right arrow key turns it
  (`codex_turned`); then I closes the menu.
- System menu: in play, Escape opens it and closes it again, each over a moment; its New Game closes
  it and replaces the player where they stand (`ResetWorld`); its Quit swaps it
  for the quit confirmation, whose Cancel returns to play; screenshots of each at rest
  (`system_menu`, `quit_confirmation`). The plan then quits by keys alone: focus starts on Resume,
  Down twice moves it to Quit and Enter chooses it; in the confirmation focus starts on Cancel, Right
  moves it to Quit, outlined (`quit_focused`), and Enter quits.

All of that is one stage, `tour`, in every smoke run. Before it, in runs that take in scenery, the
stage `campfire`: the village campfire's emitter has spawned smoke, its bounds grown above the fire,
in a screenshot (`campfire`); its crackle plays (`AmbientSound`), and stops out of earshot.

Settings start empty, so the panel starts hidden.
"""

from bevy_remote_driver import Between

from _editor import (
    GLOBAL,
    INHERITED,
    INSET,
    MESH,
    MOTION,
    NAME,
    PANEL,
    SPOT,
    VISIBILITY,
    WAIT,
    by_name,
    editor_mode,
    expect_highlight,
    game_mode,
    hold,
    named,
    view,
    wait_mode,
)
from _panoply_driver import SMOKE, PanoplyDriver, PanoplyStages, readiness_grid

BIN = "panoply"
DRIVER = PanoplyDriver
SAVED_VIEW = "panoply_editor::saved_view::EditorViewSettings"
VIRTUAL = "bevy_time::time::Time<bevy_time::virt::Virtual>"
# Far from `SPOT`, past the playground's terrain.
FAR = [400.0, 0.0, 400.0]
# The campfire in the village (`camping.exem.json#Campfire`).
CAMPFIRE = [48.47, 0.0, 60.52]
AABB = "bevy_camera::primitives::Aabb"
# The arrows fly the view at 10 m/s from the game's camera distance, 11 m, and in proportion from
# farther, as from this plan's 20 m.
CAMERA_SPEED = 10.0 * 20.0 / 11.0
# Each editor mode, and its panel where it has one.
MODES = [
    ("Realm", "RealmPanel"),
    ("Terrain", "TerrainPanel"),
    ("Scenery", "SceneryPanel"),
    ("Catalogs", None),
]

stage = PanoplyStages()


def run(driver):
    driver.present("PrimaryCamera")
    # A frame catches up at most four fixed steps, 62.5 ms at 64 Hz, so overload slows the game
    # rather than freezing it (D68).
    cap = driver.get_resource(VIRTUAL, at="context.max_delta")
    assert cap == {"secs": 0, "nanos": 62_500_000}, f"catch-up cap {cap}, not 62.5 ms"
    stage.run(driver)


@stage("scenery")
def check_campfire(driver):
    """The campfire in the village, playground precinct (0, 0), smokes: its emitter's bounds,
    which cover its particles, reach above the fire. It crackles, and stops out of earshot."""
    driver.goto(CAMPFIRE, 6.0)

    def smoking():
        boxes = [row["components"][AABB] for row in by_name(driver, "ParticleEmitter", [AABB])]
        return any(box["half_extents"][1] > 0.5 for box in boxes), lambda: f"bounds {boxes}"

    driver.wait(smoking, "smoke to rise above the fire", {"seconds": 5})
    driver.screenshot("campfire")
    driver.present("AmbientLoop")
    driver.goto(FAR, 6.0)
    driver.absent("AmbientLoop")


# One stage, since a reset ahead of each part would cost more than skipping any would save; and the
# last, since it ends by quitting.
@stage("game", SMOKE)
def check_tour(driver):
    """Everything else, a part after another, in one world."""
    driver.caption("camera")
    camera(driver)
    driver.caption("scenery")
    scenery(driver)
    driver.caption("editor")
    editor(driver)
    driver.caption("parcels")
    parcels(driver)
    driver.caption("actors")
    actors_hold(driver)
    driver.caption("screens")
    screen_holds_actors(driver)
    driver.caption("character menu")
    character_menu(driver)
    driver.caption("system menu")
    system_menu(driver)


#: Seconds after a dialog spawns by which it has opened, with margin (`OPEN_SECS` is 0.18).
OPENED = 0.4
TEXT = "bevy_ui::widget::text::Text"
# The note the player carries (`PLAYER_CARRIES`), by its row's name, and its Read.
NOTE_READ = "CharacterMenu/Latin Writing/read"
# The book the player carries, and how a paged reader's state is read.
BOOK_READ = "CharacterMenu/Fundamentals, Book 1/read"
PAGED_TEXT = "panoply_game_ui::paged_text::PagedText"
READER_PAGES = "panoply_game_ui::reader::ReaderPages"
# The goal lab's wander actor, which walks from spot to spot in its region (`actors.py`).
WANDERER = "Actor:lab.wander.actor"
WANDER_REGION = [8.62, 0.0, 238.25]
WANDER_PLAYER = [8.6, 0.2, 228.5]
INTENT = "panoply_actors::actor_control::ActorIntent"
ROUTE_TO = "panoply_actors::actor_route::RouteTo"
ANIMATION_STATE = "panoply_actors::actor_animation::ActorAnimationState"
GAITS = {"Walk", "WalkFast", "Run", "Turn"}


def component(driver, selector, type_path):
    """`type_path` on the one entity `selector` matches, or None while it has none."""
    entity = driver.select(selector)[0]
    result = driver.call(
        "world.get_components", {"entity": entity, "components": [type_path], "strict": False}
    )
    return result["components"].get(type_path)


def flat_distance(a, b):
    return ((a[0] - b[0]) ** 2 + (a[2] - b[2]) ** 2) ** 0.5


def screen_holds_actors(driver):
    """With the system menu open, a walking actor stops and stands, its route held for when the
    menu closes, when it walks on. That goals and their deadlines hold is checked by `cargo
    test`."""
    # The player is placed beside the region, as `actors.py` does, so the view stays when play
    # follows them.
    driver.mode("Edit")
    driver.goto(WANDER_REGION, 24.0)
    motion = driver.get("Actor", MOTION)
    position = WANDER_PLAYER
    motion.update(position=position, previous=position, vertical_speed=0.0, grounded=False)
    driver.set("Actor", MOTION, motion)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.present(WANDERER, timeout={"seconds": 60})
    driver.mode("Play")

    def walking():
        intent = component(driver, WANDERER, INTENT)
        return intent is not None and intent["speed"] > 0.5, lambda: f"intent {intent}"

    with driver.sped_up("the wander actor's first walk"):
        driver.wait(walking, "the wander actor to walk", {"seconds": 60})
    driver.key("Escape")
    driver.present("SystemMenu")
    driver.seconds(OPENED)
    held = driver.get(WANDERER, MOTION)["position"]
    driver.seconds(1.0)
    still = driver.get(WANDERER, MOTION)["position"]
    state = driver.get(f"{WANDERER}/HumanoidArmature", ANIMATION_STATE)
    print(f"held at {held}, then {still}, {state}")
    assert flat_distance(held, still) < 0.05, f"walked behind the menu, {held} to {still}"
    assert state not in GAITS, f"the wander actor's gait is {state} behind the menu"
    assert component(driver, WANDERER, ROUTE_TO) is not None, "the route was dropped"

    driver.key("Escape")
    driver.absent("SystemMenu")

    def walked_on():
        at = driver.get(WANDERER, MOTION)["position"]
        # Its route may have been near its end.
        return flat_distance(still, at) > 0.2, lambda: f"at {at}"

    driver.wait(walked_on, "the wander actor to walk on", {"seconds": 3})
    driver.mode("Edit")


def character_menu(driver):
    """K in play opens the character menu on Skills; a click on a tab and another tab's key each
    show theirs. In the inventory, the carried note's Read opens the reader in the menu's place, and
    closing the reader returns to the menu, which I then closes. That a row follows its category is
    checked by eye, in the screenshot."""
    driver.goto(SPOT, 20.0)
    driver.mode("Play")
    driver.key("KeyK")
    driver.expect("CharacterMenu/SkillsPanel", VISIBILITY, "Inherited")
    driver.seconds(OPENED)
    driver.click("CharacterMenu/QuestsTab")
    driver.expect("CharacterMenu/QuestsPanel", VISIBILITY, "Inherited")
    driver.expect("CharacterMenu/SkillsPanel", VISIBILITY, "Hidden")
    driver.screenshot("character_menu_tabs")
    driver.key("KeyI")
    driver.expect("CharacterMenu/ItemsPanel", VISIBILITY, "Inherited")
    driver.frames(3)
    driver.screenshot("character_menu")
    driver.click(NOTE_READ)
    driver.present("Reader")
    driver.seconds(OPENED)
    driver.screenshot("reader")
    driver.key("Escape")
    driver.absent("Reader")
    # The menu, hidden behind the reader, fades back in.
    driver.seconds(OPENED)
    # The pointer stays on the note's row, so its description shows.
    description = driver.get("CharacterMenu/ItemDescription", TEXT)
    assert "Latin" in str(description), f"the description reads {description}"
    read_book(driver)
    # The menu's key closes it only while its screen is the top one again.
    driver.key("KeyI")
    driver.absent("CharacterMenu")
    assert game_mode(driver) == "Play", f"closing the menu left {game_mode(driver)}"
    driver.mode("Edit")


def read_book(driver):
    """The carried book's Read opens it as a codex, its chapter broken into pages; the right arrow
    key turns to the next spread, and Escape closes it."""
    driver.click(BOOK_READ)
    driver.present("ReaderPages")

    def paged():
        pages = component(driver, "ReaderText", PAGED_TEXT)
        return pages is not None and pages["pages"] > 2, lambda: f"{pages}"

    driver.wait(paged, "the book's chapter to fill more than a spread", {"seconds": 3})
    driver.seconds(OPENED)
    driver.screenshot("codex")
    driver.key("ArrowRight")

    def turned():
        spread = component(driver, "ReaderPages", READER_PAGES)["spread"]
        return spread == 1, lambda: f"spread {spread}"

    driver.wait(turned, "the book to turn to its second spread", {"seconds": 1})
    driver.screenshot("codex_turned")
    driver.key("Escape")
    driver.absent("Reader")


def system_menu(driver):
    """Escape in play opens the system menu, whose New Game resets the world at once and whose Quit
    asks first; the plan ends by quitting."""
    driver.goto(SPOT, 20.0)
    driver.mode("Play")
    driver.key("Escape")
    driver.present("SystemMenu")
    # A dialog opens over a moment, drawn offscreen, so it takes clicks, and its nodes are where
    # they show, only once open.
    driver.seconds(OPENED)
    driver.screenshot("system_menu")
    driver.key("Escape")
    driver.absent("SystemMenu")

    old, stood = driver.select("Actor")[0], driver.get("Actor", MOTION)["position"]
    driver.key("Escape")
    driver.seconds(OPENED)
    driver.click("SystemMenu/NewGame")
    driver.absent("SystemMenu")
    driver.wait(
        lambda: (component(driver, "Actor", MOTION) is not None, "no ground under the player"),
        "the new player to have physics",
        WAIT,
    )
    assert driver.select("Actor")[0] != old, "a new game kept the old player"
    at = driver.get("Actor", MOTION)["position"]
    assert flat_distance(stood, at) < 0.05, f"a new game moved the player from {stood} to {at}"

    driver.key("Escape")
    driver.seconds(OPENED)
    driver.click("SystemMenu/Quit")
    driver.present("QuitConfirmation")
    driver.absent("SystemMenu")
    driver.seconds(OPENED)
    driver.screenshot("quit_confirmation")
    driver.click("QuitConfirmation/Cancel")
    driver.absent("QuitConfirmation")
    assert game_mode(driver) == "Play", f"cancelling left {game_mode(driver)}"

    # Focus starts on the safe button, Resume and then Cancel; the arrows move it.
    driver.key("Escape")
    driver.seconds(OPENED)
    driver.key("ArrowDown")
    driver.key("ArrowDown")
    driver.key("Enter")
    driver.present("QuitConfirmation")
    driver.seconds(OPENED)
    driver.key("ArrowRight")
    driver.screenshot("quit_focused")
    driver.exits("Enter")


def camera(driver):
    # Facing +z, so forward is +z and a strafe is along x.
    driver.goto(SPOT, 20.0, azimuth=0.0)
    start = view(driver)["position"]
    hold(driver, "ArrowUp", 0.5)
    forward = view(driver)["position"]
    print(f"forward: {start} to {forward}")
    assert forward[2] - start[2] == Between(0.2 * CAMERA_SPEED, 0.8 * CAMERA_SPEED), forward
    assert abs(forward[0] - start[0]) < 0.1, f"forward drifted sideways: {forward}"

    # Shift+Arrow strafes rather than turns.
    driver.press("ShiftLeft")
    hold(driver, "ArrowLeft", 0.5)
    driver.release("ShiftLeft")
    strafed = view(driver)["position"]
    print(f"strafed: {forward} to {strafed}")
    assert abs(strafed[0] - forward[0]) == Between(0.2 * CAMERA_SPEED, 0.8 * CAMERA_SPEED)
    assert abs(strafed[2] - forward[2]) < 0.1, f"strafe moved forward: {strafed}"
    # An arrow turning the view is checked with the realm panel's filter box, in `realm.py`.

    saved = driver.get_resource(SAVED_VIEW)
    assert saved["realm"] == "playground", saved
    assert all(abs(a - b) < 0.5 for a, b in zip(saved["position"], strafed)), saved

    # Zooming in brings the camera closer. (Plans run with their own settings, so this never
    # touches the developer's saved zoom.)
    driver.key("Equal")
    driver.seconds(0.4)
    near = view(driver)["camera_distance"]
    driver.key("Minus")
    driver.seconds(0.4)
    far = view(driver)["camera_distance"]
    print(f"zoomed: {near} in, {far} out")
    assert near < far, f"= did not zoom in: {near}, then {far}"


def actors_hold(driver):
    """After the tour's moves, which evict the parcels and precincts around the actors at the start,
    no actor is falling: one whose ground is gone holds still until it is built again."""
    driver.frames(10)
    rows = named(driver, [MOTION], [MOTION])
    falling = [row["components"][NAME] for row in rows if row["components"][MOTION]["falling"]]
    print(f"{len(rows)} actors with physics, {len(falling)} falling")
    assert rows, "no actor has physics"
    assert not falling, f"actors falling after the tour: {falling}"


def position(row):
    """World position from a reflected `GlobalTransform` (an affine: 3x3 matrix, translation)."""
    value = row["components"][GLOBAL]
    flat = value if isinstance(value, list) else sum(value.values(), [])
    return flat[-3:]


def scenery(driver):
    driver.present("SceneryElement", timeout=WAIT)
    driver.present("FloorRegion", timeout=WAIT)

    precincts = by_name(driver, "Precinct:")
    tiers = by_name(driver, "Tier:")
    floors = by_name(driver, "FloorRegion", [GLOBAL, INHERITED], [MESH])
    outlines = by_name(driver, "FloorOutline")
    elements = by_name(driver, "SceneryElement", [GLOBAL])
    print(
        f"{len(precincts)} precincts, {len(tiers)} tiers, {len(floors)} floor meshes, "
        f"{len(outlines)} floor outlines, {len(elements)} scenery elements"
    )
    assert tiers, "no tiers"
    assert floors, "no floor region got a mesh"
    assert all(row["components"][INHERITED] for row in floors), "a floor region is hidden"

    # Floor regions have identity transforms (their outlines are in precinct coordinates), so the
    # floors are visited at a fixed spot.
    # The element with the lowest x (then z), so each run visits the same spot, and loads the same
    # precincts, whatever order the query returns.
    element = min(elements, key=lambda row: (position(row)[0], position(row)[2]))
    spots = [("element", position(element)), ("floors", [0.0, 0.0, 0.0])]
    for label, (x, _, z) in spots:
        print(f"{label} at ({x:.1f}, {z:.1f})")
        driver.goto([x, 0.0, z], 15.0)
        driver.screenshot(label)


def editor(driver):
    """Each editor mode opens, at `SPOT`; the areas' own checks are in their plans."""
    driver.goto(SPOT, 20.0)
    assert driver.get_resource(PANEL, at="visible") is False, "panel shown at start"
    # The panel is 328 wide by default, its narrowest (`MIN_PANEL_WIDTH`), and the view starts
    # after it and the handle.
    driver.key("KeyT")
    driver.frames(10)
    assert driver.get_resource(PANEL, at="visible") is True, "T did not show the panel"
    left = driver.get_resource(INSET, at="left")
    assert left == Between(328.0, 348.0), f"view not beside the panel: inset {left}"
    assert editor_mode(driver) == "Realm", f"started in {editor_mode(driver)}"

    for mode, panel in MODES:
        driver.click(f"{mode}Mode")
        wait_mode(driver, editor_mode, mode)
        expect_highlight(driver, f"{mode}Mode")
        if panel:
            driver.present(panel)
        driver.frames(5)
        driver.screenshot(f"{mode.lower()}_mode")

    driver.click("PlayMode")
    wait_mode(driver, game_mode, "Play")
    driver.key("F2")
    wait_mode(driver, game_mode, "Edit")
    assert editor_mode(driver) == "Catalogs", f"F2 returned to {editor_mode(driver)}"

    driver.key("KeyT")
    driver.frames(10)
    assert driver.get_resource(INSET, at="left") == 0.0, "view still inset with the panel hidden"


def parcel_visibility(driver):
    """Map of parcel name to its `Visibility`."""
    return {
        row["components"][NAME]: row["components"][VISIBILITY]
        for row in named(driver, [VISIBILITY], [VISIBILITY])
        if row["components"][NAME].startswith("Parcel:")
    }


def visible_ground(driver):
    return sum(
        1
        for row in named(driver, [INHERITED], [INHERITED])
        if row["components"][NAME] == "Ground" and row["components"][INHERITED]
    )


def report(driver, label):
    cached = parcel_visibility(driver)
    hidden = sum(1 for v in cached.values() if v == "Hidden")
    print(
        f"{label}: {len(cached)} parcels cached, {hidden} hidden, "
        f"{visible_ground(driver)} ground meshes visible"
    )
    return cached


def parcels(driver):
    driver.goto(SPOT, 20.0)
    first = report(driver, "first spot")
    in_view = {name for name, v in first.items() if v != "Hidden"}
    assert in_view, "no parcels in view"
    # Once `goto` has waited for the view, the survey shows nothing left to do, and the same
    # parcels shown as the query above.
    survey = driver.readiness()
    print(readiness_grid(survey))
    stuck = [p for p in survey["parcels"] + survey["precincts"] if p["pending"]]
    assert survey["ready"] and not stuck, f"still pending after goto: {stuck[:5]}"
    shown = sum(1 for p in survey["parcels"] if p["shown"])
    assert shown == len(in_view), f"survey shows {shown} parcels, the query {len(in_view)}"

    driver.goto(FAR, 20.0)
    second = report(driver, "far spot")
    stale = [name for name in in_view if name in second]
    still_shown = [name for name in stale if second[name] != "Hidden"]
    print(f"first spot's parcels still cached: {len(stale)}, of which shown: {len(still_shown)}")
    assert not still_shown, f"out-of-view parcels still shown: {still_shown[:5]}"
