"""The editor's property panes, below the scenery tools' lists and in catalogs mode: one
representative field, and the catalog entries a floor, terrain effect or particle effect edits,
each saved and restored.

    bevy-remote-driver plans/properties.py

- Floors: the floor tool lists the floor catalog's entries, and the chosen one's fields show in a
  pane with no aspects button. Raising a floor type rebuilds the floors of that type, undoably,
  and Save writes that one line into its catalog (restored afterwards).
- Terrain effects: the terrain effect tool lists the effects, the hole among them. Raising the
  tilled rows rebuilds the ground under them, and Save writes that one line.
- Exemplars: the chosen actor's properties show below the list, its own pane, then one per aspect.
  A number typed there changes it, undoably, its drag rounded, and a color shows in its swatch.
  Save writes that one line into its catalog, the reload brings the edit back, and the undone edit
  saved leaves the file as it was. Inherited aspects show dim, and an aspect's required aspects
  that the exemplar lacks follow it; + adds one, the pencil overrides an inherited one, and ×
  reverts it.
- Dialogue sets: an actor's set is chosen from its button's picker of the files in `dialogue/`.
- Entry fields: the campfire's effect shows its entry's label, and its button opens a chooser of
  the particle effects.
- Starting contents: added to a chest, their button opens a dialog counting every item, and a
  count saved there is written into the chest's entry (restored afterwards).
- Text commit: a map key retyped and left by a click is committed, and Save writes the rename.
- Catalogs mode: the kinds of catalog entry, particle effects among them, each listing its entries
  and the chosen one's fields; a rate saved writes that one line. Items list beside them, an item's
  aspects showing as an exemplar's do; a stack size saved writes that one line, and so does an icon
  chosen from its button's picker of files.

The other fields' edits, and the lines each saves, are checked by `cargo test`
(`properties/edit.rs`, `panoply_exemplar`'s `save.rs`). Settings start empty, so the panel starts
hidden.
"""

from _editor import (
    ASSETS,
    NUMERIC,
    SPOT,
    TEXT,
    WAIT,
    choose,
    editor_mode,
    expect_choice,
    expect_disabled,
    expect_marker,
    f32,
    open_editor,
    restore,
    retype,
    save,
    saved_diff,
    scenery_tool,
    undo,
    wait_mode,
)
from _panoply_driver import PanoplyDriver

BIN = "panoply"
DRIVER = PanoplyDriver
TAGS = ["editor"]
PRECISION = "bevy_feathers::controls::number_input::NumberInputPrecision"
COLOR = "bevy_feathers::controls::color_input::ColorInputValue"
SCROLL = "bevy_ui::ui_node::ScrollPosition"
CHARACTERS = ASSETS / "exemplars" / "characters.exem.json"
FURNISHINGS = ASSETS / "exemplars" / "furnishings.exem.json"
FLOORS = ASSETS / "catalog" / "floors.floor.json"
TERRAIN_EFFECTS = ASSETS / "catalog" / "terrain-effects.terrainfx.json"
PARTICLES = ASSETS / "catalog" / "particles.particles.json"
ITEMS = ASSETS / "exemplars" / "items.exem.json"
# Inside the playground's precinct (0, 0), among its floors.
FLOORS_SPOT = [8.0, 0.0, 8.0]
# The tilled rows (`Tilled.Z`) in the playground's precinct (1, 0).
TILLED_SPOT = [73.0, 0.0, 26.0]


def run(driver):
    driver.goto(FLOORS_SPOT, 15.0)
    open_editor(driver, "Scenery")
    driver.caption("floors")
    floor_entries(driver)
    driver.caption("terrain effects")
    terrain_effects(driver)
    driver.caption("exemplars")
    driver.click("PlaceActor")
    wait_mode(driver, scenery_tool, "PlaceActor")
    exemplar_properties(driver)
    driver.caption("dialogue set")
    dialogue_set(driver)
    driver.caption("entry field")
    driver.click("PlaceFixture")
    wait_mode(driver, scenery_tool, "PlaceFixture")
    entry_field(driver)
    driver.caption("starting contents")
    starting_contents(driver)
    driver.caption("text commit")
    text_commit(driver)
    driver.caption("catalogs mode")
    catalogs_mode(driver)
    driver.exits("Escape")


def floor_entries(driver):
    """The floor tool lists the floors, catalog entries, and the chosen one's fields show below the
    list, in a pane with no aspects button. Raising a floor type rebuilds the floors of that type at
    the playground's origin, undoably, and Save writes the edit into that entry alone."""
    driver.present("Exemplars/MossyPaversBordered", timeout=WAIT)
    driver.present("Exemplars/WoodWalnut")
    driver.absent("Exemplars/CottageWall")
    choose(driver, "floor", "MossyPaversBordered")
    raise_input = "Properties/raise/input"
    driver.expect(raise_input, NUMERIC, f32(0.0))
    driver.absent("PaneHeader/aspects")
    driver.screenshot("floor_entry")
    retype(driver, raise_input, "0.5")
    driver.key("Enter")
    driver.expect(raise_input, NUMERIC, f32(0.5))
    driver.frames(10)
    driver.screenshot("floor_raised")
    row = "Exemplars/MossyPaversBordered"
    driver.click(row)
    undo(driver)
    driver.expect("Toast/ToastText", TEXT, "Undo: Set MossyPaversBordered.raise")
    driver.expect(raise_input, NUMERIC, f32(0.0))
    undo(driver, redo=True)
    driver.expect(raise_input, NUMERIC, f32(0.5))
    saved_diff(driver, FLOORS, row, ["-    }", "+    },", '+    "raise": 0.5'])
    driver.click("Exemplars/ClearFilter")


def terrain_effects(driver):
    """The terrain effect tool lists the effects, catalog entries, the hole among them, and the
    chosen one's variant and fields show below the list. Raising the tilled rows in the
    playground's precinct (1, 0) rebuilds the ground under them, and Save writes the edit into that
    entry alone."""
    driver.click("DrawTerrainFx")
    wait_mode(driver, scenery_tool, "DrawTerrainFx")
    driver.goto(TILLED_SPOT, 15.0)
    driver.present("Exemplars/Tilled.Z", timeout=WAIT)
    driver.present("Exemplars/Hole")
    driver.absent("Exemplars/MossyPaversBordered")
    choose(driver, "terrain_fx", "Tilled.Z")
    elevation = "Properties/elevation/input"
    driver.expect(elevation, NUMERIC, f32(0.3))
    driver.absent("PaneHeader/aspects")
    driver.screenshot("terrain_effect_entry")
    retype(driver, elevation, "1")
    driver.key("Enter")
    driver.expect(elevation, NUMERIC, f32(1.0))
    driver.frames(10)
    driver.screenshot("terrain_effect_raised")
    saved_diff(
        driver,
        TERRAIN_EFFECTS,
        "Exemplars/Tilled.Z",
        ['-      "elevation": 0.3,', '+      "elevation": 1,'],
    )
    driver.click("Exemplars/ClearFilter")
    driver.goto(SPOT, 20.0)


def dialogue_set(driver):
    """An actor's dialogue set shows its file and label, and its button opens a picker of the files
    in `dialogue/`, each holding its sets. One chosen from another file shows on the row; undone, so
    nothing is saved."""
    choose(driver, "actor", "TestChar2")
    pick = "Properties/Dialogues/sets/#1/pick"
    driver.expect(f"{pick}/name", TEXT, "playground#Guardsman", timeout=WAIT)
    driver.click(pick)
    driver.present("DialogueSetPicker/playground/Guardsman", timeout=WAIT)
    driver.click("DialogueSetPicker/tambry")
    driver.present("DialogueSetPicker/tambry/Guardsman", timeout=WAIT)
    driver.screenshot("dialogue_set_picker")
    driver.click("DialogueSetPicker/tambry/Guardsman")
    driver.click("DialogueSetPicker/Save")
    driver.absent("DialogueSetPicker")
    driver.expect(f"{pick}/name", TEXT, "tambry#Guardsman", timeout=WAIT)
    driver.click("Exemplars/TestChar2")
    undo(driver)
    driver.expect(f"{pick}/name", TEXT, "playground#Guardsman", timeout=WAIT)
    driver.click("Exemplars/ClearFilter")


def entry_field(driver):
    """A field naming a catalog entry, the campfire's smoke, shows the entry's label, and its button
    opens a chooser of that kind's entries. Shown wired only; Cancel leaves the field."""
    choose(driver, "fixture", "Campfire")
    pick = "Properties/ParticleEmitters/effect/pick"
    driver.expect(f"{pick}/name", TEXT, "WhiteSmoke", timeout=WAIT)
    driver.click(pick)
    driver.present("EntryChooser/WhiteSmoke", timeout=WAIT)
    driver.screenshot("entry_chooser")
    driver.click("EntryChooser/Cancel")
    driver.absent("EntryChooser")
    driver.click("Exemplars/ClearFilter")


def starting_contents(driver):
    """A chest's starting contents: Aspects… adds them, and their row's button opens a dialog of
    every item under its category. A count typed there and saved shows on the row and is written
    into the chest's entry. Shown wired once; what Save keeps is checked by `cargo test`
    (`contents_dialog.rs`). The catalog goes back however the checks end."""
    choose(driver, "fixture", "ChestLarge")
    original = FURNISHINGS.read_bytes()
    try:
        driver.click("PaneHeader/aspects")
        driver.click("AspectChooser/StartingContents")
        driver.click("AspectChooser/Save")
        name = "Properties/StartingContents/pick/name"
        driver.expect(name, TEXT, "none", timeout=WAIT)
        driver.click("Properties/StartingContents/pick")
        # The first row, so it shows without scrolling.
        count = "ContentsDialog/Axe/count"
        driver.expect(count, NUMERIC, {"I64": 0}, timeout=WAIT)
        driver.screenshot("contents_dialog")
        retype(driver, count, "4")
        driver.key("Enter")
        driver.expect(count, NUMERIC, {"I64": 4})
        driver.click("ContentsDialog/Save")
        driver.absent("ContentsDialog")
        driver.expect(name, TEXT, "Axe ×4", timeout=WAIT)
        save(driver)
        saved = FURNISHINGS.read_text()
        assert '"exemplars/weapons.exem.json#Axe": 4' in saved, "the count was not saved"
    finally:
        restore(FURNISHINGS, original)
    driver.click("Exemplars/ClearFilter")


def text_commit(driver):
    """A text typed into an input and left by a click, not Enter, is committed: the anvil's mark
    renamed from `use` to `used`. The click moves focus a frame stage before the input hears it
    lost, so this is the path where the panel once wrote the old text back first. Save writes the
    rename into that entry alone."""
    choose(driver, "fixture", "Anvil")
    retype(driver, "Properties/SceneryMarks/use/key", "used")
    row = "Exemplars/Anvil"
    driver.click(row)
    driver.present("Properties/SceneryMarks/used/key", timeout=WAIT)
    driver.absent("Properties/SceneryMarks/use")
    saved_diff(driver, FURNISHINGS, row, ['-        "use": [', '+        "used": ['])
    driver.click("Exemplars/ClearFilter")


def catalogs_mode(driver):
    """Catalogs mode lists the kinds of catalog entry; choosing particle effects lists them, and the
    chosen one's fields show below. A rate typed there is saved into that entry alone. Items, a
    kind of exemplar, list and save likewise."""
    driver.click("CatalogsMode")
    wait_mode(driver, editor_mode, "Catalogs")
    driver.click("Kinds/Particle effect")
    row = "Entries/WhiteSmoke"
    driver.present(row, timeout=WAIT)
    driver.absent("Entries/MossyPaversBordered")
    driver.click(row)
    rate = "Properties/rate/input"
    driver.expect(rate, NUMERIC, f32(6.0), timeout=WAIT)
    driver.screenshot("catalogs_mode")
    retype(driver, rate, "30")
    driver.key("Enter")
    driver.expect(rate, NUMERIC, f32(30.0))
    saved_diff(driver, PARTICLES, row, ['-    "rate": 6,', '+    "rate": 30,'])

    # Items, exemplars listed beside the entries: linen's aspects, its category an entry, and a
    # stack size saved into that exemplar alone.
    driver.click("Kinds/Item")
    row = "Entries/Linen"
    driver.present(row, timeout=WAIT)
    driver.absent("Entries/WhiteSmoke")
    driver.click(row)
    driver.expect("Properties/Item/category/pick/name", TEXT, "Ingredient", timeout=WAIT)
    stack = "Properties/Stackable/max/input"
    driver.expect(stack, NUMERIC, {"I64": 20})
    driver.screenshot("item_exemplar")
    retype(driver, stack, "40")
    driver.key("Enter")
    driver.expect(stack, NUMERIC, {"I64": 40})
    saved_diff(driver, ITEMS, row, ['-        "max": 20', '+        "max": 40'])

    # An asset file field: linen's icon, a path typed or chosen from the icons' folders, its own
    # folder open. Chosen once, to show it wired; listing is checked by `cargo test`
    # (`model_picker.rs`).
    driver.click(row)
    # The input's text is not readable by a plan; the saved line shows the choice.
    icon = "Properties/Item/icon"
    driver.present(f"{icon}/input")
    driver.click(f"{icon}/pick")
    driver.present("FilePicker/items/cloth-silk", timeout=WAIT)
    driver.screenshot("file_picker")
    driver.click("FilePicker/items/cloth-silk")
    driver.click("FilePicker/Save")
    driver.absent("FilePicker")
    saved_diff(
        driver,
        ITEMS,
        row,
        [
            '-        "icon": "icons/items/cloth-linen.png"',
            '+        "icon": "icons/items/cloth-silk.png"',
        ],
    )


def exemplar_properties(driver):
    """The chosen exemplar's properties show below the list: its own pane, then one per aspect. A
    number typed into one changes the exemplar, undoably."""
    driver.present("Exemplars/FeralDogAlpha", timeout=WAIT)
    driver.click("Exemplars/Filter")
    driver.type("FeralDogAlpha")
    driver.click("Exemplars/FeralDogAlpha")
    expect_choice(driver, "actor", "FeralDogAlpha")
    driver.present("Properties/extends")
    scale = "Properties/ActorScale/input"
    loaded = f32(1.2)
    edited = f32(1.5)
    driver.expect(scale, NUMERIC, loaded)
    # Its `Precision` rounds a drag to two places.
    expect_marker(driver, scale, PRECISION, True, ("rounded", "unrounded"))
    # A color's input holds it: Fur is #a68d6b, its channels as `f32`s.
    fur = {
        "Srgba": {
            "red": 0.6509804129600525,
            "green": 0.5529412031173706,
            "blue": 0.41960784792900085,
            "alpha": 1.0,
        }
    }
    driver.expect("Properties/Colors/Fur/value/input", COLOR, fur)
    driver.screenshot("exemplar_properties")
    driver.click(scale)
    driver.key("End")
    for _ in range(8):
        driver.key("Backspace")
    driver.type("1.5")
    driver.key("Enter")
    driver.expect(scale, NUMERIC, edited)
    # Undo goes back to the value before the edit, and redo forward again. The input keeps the
    # keys, which the history waits for: the list takes them back.
    driver.click("Exemplars/FeralDogAlpha")
    undo(driver)
    driver.expect("Toast/ToastText", TEXT, "Undo: Set ActorScale")
    driver.expect(scale, NUMERIC, loaded)
    undo(driver, redo=True)
    driver.expect(scale, NUMERIC, edited)

    # Save writes the edit into the catalog, changing that line and no other. The original goes
    # back however the checks end.
    original = CHARACTERS.read_bytes()
    try:
        expect_disabled(driver, "Save", False)
        save(driver)
        changed = [
            (before, after)
            for before, after in zip(
                original.decode().splitlines(), CHARACTERS.read_text().splitlines()
            )
            if before != after
        ]
        assert changed == [('      "ActorScale": 1.2', '      "ActorScale": 1.5')], changed
        # The reload brings the edit back from the file.
        driver.expect(scale, NUMERIC, edited)
        # Undone and saved again, the file is as it was.
        driver.click("Exemplars/FeralDogAlpha")
        undo(driver)
        driver.expect(scale, NUMERIC, loaded)
        save(driver)
        assert CHARACTERS.read_bytes() == original, "saving the undone edit changed the catalog"
    finally:
        restore(CHARACTERS, original)
    driver.click("Exemplars/ClearFilter")

    # The skirmisher's panes: those it inherits, Skin among them, dim and collapsed; after an
    # aspect, those it requires that the exemplar lacks, each a header with a +: `Combatant`
    # requires `Health`. Checked by eye in `aspect_panes.png`. + adds Health, and undo takes it
    # out; the pencil overrides Skin, and × reverts it. Saved, the catalog is as it was.
    driver.click("Exemplars/Filter")
    driver.type("CrimsonWatchSkirmisher")
    row = "Exemplars/CrimsonWatchSkirmisher"
    driver.click(row)
    expect_choice(driver, "actor", "CrimsonWatchSkirmisher")
    driver.present("Properties/Health/header/add")
    driver.present("Properties/Skin/header/override")
    # Scrolled to the end, which layout clamps to, where the missing Health follows Combatant.
    driver.set("Properties/Rows", SCROLL, [0.0, 10000.0])
    driver.frames(2)
    driver.screenshot("aspect_panes")
    original = CHARACTERS.read_bytes()
    try:
        driver.click("Properties/Health/header/add")
        driver.present("Properties/Health/header/remove", timeout=WAIT)
        driver.click(row)
        undo(driver)
        driver.expect("Toast/ToastText", TEXT, "Undo: Add CrimsonWatchSkirmisher.Health")
        driver.present("Properties/Health/header/add", timeout=WAIT)
        driver.click("Properties/Skin/header/override")
        driver.present("Properties/Skin/header/remove", timeout=WAIT)
        driver.screenshot("aspect_overridden")
        driver.click("Properties/Skin/header/remove")
        driver.present("Properties/Skin/header/override", timeout=WAIT)
        save(driver)
        assert CHARACTERS.read_bytes() == original, "an undone add and a revert changed the catalog"
    finally:
        restore(CHARACTERS, original)
    driver.click("Exemplars/ClearFilter")
