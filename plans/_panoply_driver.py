"""Panoply's own steps, for its plans: `from _panoply_driver import PanoplyDriver`, then
`DRIVER = PanoplyDriver`."""

import time
from contextlib import contextmanager

from bevy_remote_driver import Driver, Stages, step

# What a stage can check, chosen with `-t` when a chunk changed it.
AREAS = {
    "actors",  # Placing, loading, reloading and despawning them.
    "combat",
    "dialogue",  # Conversations, and quests through them.
    "game",  # `game.py`'s tour.
    "goals",
    "interaction",  # Doors, switches, signs.
    "movement",
    "navigation",
    "scenery",  # What precincts place that is not an actor: traps, cutaways, particles.
}
# The tag of the few stages every run includes. A new stage goes without: it runs with its area and
# in the day's full run, so forgetting it costs a day at most, where the reverse slows every run.
SMOKE = "smoke"

GOTO = "panoply_core::viewpoint::GotoLocation"
VIRTUAL = "bevy_time::time::Time<bevy_time::virt::Virtual>"
# Under the catch-up cap of 4 fixed steps a frame (D68) at 60 fps; 4× would be clipped.
FAST = 3.0
MODE = "panoply_core::game_mode::GameMode"
MODE_SETTINGS = "panoply_editor::mode_selector::EditorModeSettings"
VIEW_READY = "panoply_editor::diagnostics::view_ready::ViewReady"
READINESS = "panoply.readiness"
WINDOW = "bevy_window::window::Window"
WINDOW_EVENT = "bevy_window::event::WindowEvent"
INSET = "panoply_core::viewport::ViewportInset"
COMBAT_LOG = "panoply_actors::combat_log::CombatLog"
MOTION = "panoply_actors::actor_physics::ActorMotion"
RESET = "panoply_core::reset::ResetWorld"
RUN_ACTION = "panoply_saga::run_action::RunAction"

# Grid cells for a parcel's first pending stage; a ready parcel is `o` when shown, `.` when hidden.
STAGE_CELLS = {"fx": "f", "ground": "g", "water": "w", "flora": "l", "flora-scenes": "s"}

# A cold start loads and warms every model before the first view is ready.
READY_TIMEOUT = {"seconds": 60}
# Rendering runs a frame behind, so what was built last needs a frame or two to be drawn.
RENDER_FRAMES = 2


class PanoplyDriver(Driver):
    @step
    def goto(self, position, distance=None, azimuth=None, realm="playground", wait=True):
        """Moves the viewpoint to `position`, `[x, y, z]` in meters, in `realm`; at camera
        `distance` and facing `azimuth` (radians; 0 faces +z, pi/2 faces +x) when given. Then
        waits until the area around it has loaded and been drawn (`ViewReady`), unless `wait` is
        false, as for a plan that measures the load itself."""
        value = {"realm": realm, "position": list(position)}
        if distance is not None:
            value["camera_distance"] = distance
        if azimuth is not None:
            value["azimuth"] = azimuth
        # Not the `message` and `frames` steps, so a failure report names `goto`.
        self._send(GOTO, value)
        if not wait:
            return

        def check():
            ready = self.call("world.get_resources", {"resource": VIEW_READY})["value"]
            here = (
                ready["realm"] == realm
                and all(abs(a - b) < 1e-3 for a, b in zip(ready["position"], position))
                and (distance is None or abs(ready["camera_distance"] - distance) < 1e-3)
            )
            # On failure, the report adds the survey, to show what is stuck where.
            return here and ready["ready"], lambda: f"{ready}\n{readiness_grid(self.readiness())}"

        self.wait(check, f"the view at {realm} {list(position)} to load", READY_TIMEOUT)
        self._until(self.frame() + RENDER_FRAMES)

    @step
    def mode(self, mode):
        """Switches the app to `mode`, `"Play"` or `"Edit"` (`GameMode`; a plan starts in Edit),
        as the editor's mode selector does, and waits until it is there. In play the movement keys
        drive the player's actor, and `goto` moves the actor too."""
        self.set_resource(MODE_SETTINGS, mode, at="game_mode")

        def check():
            current = self.get_resource(f"bevy_state::state::resources::State<{MODE}>")
            return current == mode, lambda: f"in {current}"

        self.wait(check, f"the mode {mode}", {"seconds": 2})

    @step
    def reset(self):
        """Returns to Edit and puts the world back to its authored state (`ResetWorld`), then waits
        until what it spawned again has loaded and the player stands on the ground. The player is a
        new actor where the old one stood, and the view stays: say where they should be next."""
        start = time.monotonic()
        self.mode("Edit")
        # After play the view goes on following the player, and is not ready until it has caught up,
        # up to half a minute. Going to where it is ends that.
        view = self.call("world.get_resources", {"resource": VIEW_READY})["value"]
        self._send(GOTO, {"realm": view["realm"], "position": view["position"]})
        self._until(self.frame() + 1)
        self._write("world.trigger_event", {"event": RESET})
        # `ViewReady` sees what the reset marked only from the next frame.
        self._until(self.frame() + RENDER_FRAMES)

        def check():
            ready = self.call("world.get_resources", {"resource": VIEW_READY})["value"]
            return ready["ready"], lambda: f"{ready}\n{readiness_grid(self.readiness())}"

        self.wait(check, "the reset world to load", READY_TIMEOUT)
        loaded = time.monotonic()

        def standing():
            entities = self.select("Actor")
            if len(entities) != 1:
                return False, f"{len(entities)} players"
            found = self.call(
                "world.get_components",
                {"entity": entities[0], "components": [MOTION], "strict": False},
            )["components"]
            return MOTION in found, "no ground under the player"

        self.wait(standing, "the player to have physics", {"seconds": 10})
        now = time.monotonic()
        print(f"reset: {now - start:.2f} s, {loaded - start:.2f} of them the view")

    @step
    def run_action(self, entity, action):
        """Runs a SAGA module's `pub` action on `entity`, its `self`, by its full name, as
        `package::trials::playground::one_henchman`, and waits until it has run (`RunAction`). One
        that fails logs an error."""
        self.call(
            "world.insert_components",
            {"entity": entity, "components": {RUN_ACTION: {"action": action}}},
        )

        def check():
            found = self.call(
                "world.get_components",
                {"entity": entity, "components": [RUN_ACTION], "strict": False},
            )
            return RUN_ACTION not in found["components"], "still loading its module"

        self.wait(check, f"{action} to run", {"seconds": 5})

    @contextmanager
    def sped_up(self, what, speed=FAST):
        """Runs game time at `speed` inside the block, for a wait on actors walking (D173), or below
        1× to widen a moment the plan's steps must land in, as an option's fade. The fixed step
        keeps its length, so physics and bumping behave as at 1×; but each frame shows `speed`
        times as much, so a check of a passing moment, or a screenshot, goes after the block.
        Prints the block's wall time and the speed reached, which a slow frame clips."""
        self.set_resource(VIRTUAL, speed, at="context.relative_speed")
        start = time.monotonic()
        try:
            yield
        finally:
            effective = self.get_resource(VIRTUAL, at="context.effective_speed")
            self.set_resource(VIRTUAL, 1.0, at="context.relative_speed")
            print(f"sped up {what}: {time.monotonic() - start:.1f} s at {effective:.2f}×")

    @contextmanager
    def combat_logged(self, beats=4):
        """Records combat inside the block (`CombatLog`), for `combat_events` to read. If the block
        fails, prints what happened in the last `beats` beats that anything did."""
        # Through `call`, not the steps, so that a failure's report names the step that failed.
        self._record_combat(True)
        try:
            yield
        except Exception:
            try:
                print(combat_tail(self.combat_log(), beats))
            except Exception as error:
                print(f"no combat log: {error}")
            raise
        self._record_combat(False)

    def _record_combat(self, recording):
        self.call(
            "world.mutate_resources",
            {"resource": COMBAT_LOG, "path": ".recording", "value": recording},
        )

    def combat_log(self):
        """The combat log's entries, the oldest first: each a `beat`, a time `at` and an `event`,
        `{kind: fields}`, whose actors are an `entity` and a `name`."""
        return self.call("world.get_resources", {"resource": COMBAT_LOG})["value"]["entries"]

    def combat_events(self, kind, since=0):
        """The fields of each event of `kind` (`CombatEvent`), leaving out the log's first `since`
        entries."""
        events = [entry["event"] for entry in self.combat_log()[since:]]
        return [event[kind] for event in events if kind in event]

    def readiness(self):
        """The readiness survey (`panoply.readiness`): the viewpoint, `ready` and `waiting_on`
        as `ViewReady` has them, and each loaded parcel and precinct with what it still waits
        on. `readiness_grid` prints it."""
        return self.call(READINESS)

    def camera(self):
        """The primary camera's entity."""
        return self.select("PrimaryCamera")[0]


class PanoplyStages(Stages):
    """The driver's `Stages`, each tagged with one or more of `AREAS`, and `SMOKE` where it is its
    area's check for every run: `@stage("goals", SMOKE)`. Each starts in Edit, in a reset world
    (`PanoplyDriver.reset`), and puts the player and the view where it needs them."""

    def __call__(self, *tags):
        areas = [tag for tag in tags if tag != SMOKE]
        if not areas or not AREAS.issuperset(areas):
            raise ValueError(f"a stage is tagged with one or more of {sorted(AREAS)}, not {areas}")
        return super().__call__(*tags)

    def before(self, driver):
        print(f"stage: {driver.current_caption}")
        driver.reset()


def view_points(driver):
    """The window, its scale, and two points in logical pixels: the middle of the view and one
    near its top-left corner."""
    row = driver.call(
        "world.query", {"data": {"components": [WINDOW]}, "filter": {"with": [WINDOW]}}
    )[0]
    resolution = row["components"][WINDOW]["resolution"]
    scale = resolution["scale_factor_override"] or resolution["scale_factor"]
    inset = driver.get_resource(INSET)
    width = resolution["physical_width"] / scale - inset["left"] - inset["right"]
    height = resolution["physical_height"] / scale - inset["top"] - inset["bottom"]
    middle = (inset["left"] + width / 2, inset["top"] + height / 2)
    corner = (inset["left"] + 20, inset["top"] + 20)
    return row["entity"], scale, middle, corner


def move_pointer(driver, window, scale, point):
    """Moves the pointer to `point`, in logical pixels, and lets picking see it."""
    x, y = point
    driver.message(
        WINDOW_EVENT,
        {
            "CursorMoved": {
                "window": window,
                "position": [x, y],
                "physical_position": [x * scale, y * scale],
                "delta": None,
            }
        },
    )
    driver.frames(3)


def button(driver, window, state):
    """Presses or releases the primary mouse button where the pointer is."""
    driver.message(
        WINDOW_EVENT,
        {"MouseButtonInput": {"button": "Left", "state": state, "window": window}},
    )
    driver.frames(3)


def combat_tail(entries, beats):
    """The entries of the log's last `beats` beats that have any, as text, a line each."""
    # A beat's number may come again in the next fight, so the beats are counted by their changes.
    start, seen = len(entries), 0
    while start > 0:
        if start == len(entries) or entries[start - 1]["beat"] != entries[start]["beat"]:
            seen += 1
            if seen > beats:
                break
        start -= 1

    def shown(value):
        if isinstance(value, dict):
            if value.keys() == {"entity", "name"}:
                return f"{value['name'] or 'unnamed'} ({value['entity']})"
            return " ".join(f"{key} {shown(field)}" for key, field in value.items())
        if isinstance(value, list):
            return f"[{', '.join(map(shown, value))}]"
        return f"{value:.2f}" if isinstance(value, float) else str(value)

    lines = [
        f"  beat {entry['beat']}, {entry['at']:.2f} s: {shown(entry['event'])}"
        for entry in entries[start:]
    ]
    return "\n".join(["the last beats of combat:", *(lines or ["  nothing logged"])])


def readiness_grid(survey):
    """The survey as text: the viewpoint's realm's parcels as a grid, rows by increasing z, so
    south (-z) is at the top, one cell per parcel (`STAGE_CELLS`), then each precinct still
    waiting."""
    realm = survey["viewpoint"]["realm"]
    cells = {}
    for parcel in survey["parcels"]:
        if parcel["realm"] != realm:
            continue
        pending = [code.split(":")[0] for code in parcel["pending"]]
        cell = STAGE_CELLS.get(pending[0], "?") if pending else "o" if parcel["shown"] else "."
        cells[(parcel["x"], parcel["z"])] = cell
    lines = [
        f"{realm} at {survey['viewpoint']['position']}: ready {survey['ready']}, "
        f"waiting on {survey['waiting_on']!r}, models {survey['models']!r}"
    ]
    if cells:
        xs = [x for x, _ in cells]
        zs = [z for _, z in cells]
        lines.append(f"parcels x {min(xs)}..{max(xs)}, z {min(zs)}..{max(zs)}:")
        for z in range(min(zs), max(zs) + 1):
            row = "".join(cells.get((x, z), " ") for x in range(min(xs), max(xs) + 1))
            lines.append(f"  {z:4} {row}")
    for precinct in survey["precincts"]:
        if precinct["pending"] and precinct["realm"] == realm:
            lines.append(
                f"precinct {precinct['x']} {precinct['z']} ({precinct['asset']}): "
                f"{', '.join(precinct['pending'])}"
            )
    return "\n".join(lines)
