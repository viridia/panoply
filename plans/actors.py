"""Actors: the player's actor falls onto a floor in the playground and stays there, with one
skeleton (D28), plays its idle clip from the shared clips file, wears its hair and its exemplar's
colors, and holds a sword in its right hand. W walks it away from the camera, turning it to
match, with the camera following, and S backs it up; facing the camera, W turns it in place
before it walks. A slope steeper than 45° stops it, and it
slides down one it is dropped onto, and plays its blocked state where it cannot advance. It steps
up a curb's height. Travel (`TravelTo`) takes it to a point, and W pre-empts it.
Its clip follows its speed: stand, walk (backward when backing up), fast walk and run. Dropped,
it plays falling, landing, then standing; and it turns on the spot toward a target behind it.
Precincts place their actors, facing as placed, and a precinct's actors despawn with it. Standing
actors rest (`ActorResting`), and wake when sent travelling or when a precinct's colliders go.
Fallen into a hole or off the map, the actor is put back where it last stood. Its character file
reloaded, it is rebuilt with its hair and sword. The player's character is swapped for a reshari
where it stands, and back (`PlayerAvatar`). An exemplar file edited on disk reaches the actors whose
exemplars extend the one changed.
The movement keys drive the actor only in play (`GameMode`); in editing W moves the camera. In
play the arrows do as WASD, and Go To moves the actor. Facing a chest shows its prompt, and E
opens it on the container screen, whose rows the player takes, and shuts it. A shut door blocks the actor; E opens it, its leaf pushing aside an actor in
its swing, and an opened gate lets it through. Facing the wall switch shows Use, and E throws it, its lever following the
state the interaction writes. The switch in the armory's basement opens and shuts the metal door
bound to it. Facing the goal lab's signpost shows Read, and E opens the reader
on its two lines, which Escape closes. In play the player's portrait stands top left. A click on
the skirmisher targets it, a ring under it and its portrait top right, and the action bar below;
facing it shows Target, then Attack, and four blows kill it, which lets go of it: by the bar's 1 key, a click
on its Strike, a second click on it, and E. The first blow starts combat, which keeps the bar
with no target until its death ends it; X peeks at the bar.
The lair's test spear trap lowers its spears as the actor comes near, a reactive formula's
`proximity`, and raises them as it leaves. The lair's test guardsman patrols his path in play,
posing at its end, as his goals say, holds still while editing, and is back where he was placed
when play ends; faced, he offers Talk, and E opens a conversation whose lines come one at a
time, timed or skipped, that clicks and Escape go through, after which he walks on. He asks for his
lunch, which the player fetches from its sarcophagus and hands over. The goal lab's path actor opens the door of its pen on its route, goes through
and shuts it behind, then walks its square and, at the corner by the sign, faces the sign and
waits. Approached within 2 m on its square, it stops and faces the player, and once the player
leaves, walks on to the end of its leg. The lab's smith works at the nearer side of its anvil and is not pushed while it works;
its cook, sent nearer its pot than anyone can stand, stays put. Its arena's actor follows the
player round a pillar without a stop, and goes home once they leave. Its parking actor sits on a
chair whose table leaves no room to stand, and lies in a bed, which it leaves by the side the player
does not stand at. A click on the ground sends the player there by a route. In a house, in
play,
the floor above is cut away (R15).
The navigation input of precincts (0, 0) and (1, 0) is written to `panoply_nav`'s fixtures, which
its tests read; over unchanged content it writes the same bytes.

    bevy-remote-driver plans/actors.py

Looks at it from camera distance 20, mid-clip, so the outlines can be seen to
follow the pose. Checked by eye in `actor.png`: dark green tunic, teal sleeves, fair hair, near-black
legs, not the file's default materials; the hair, outlined, sits on the head. Its hair's shine is in
`lighting.py`. In `reshari_player.png`, a reshari holds the player's sword. In `walked.png`, the actor stands
in the view's center facing away from the camera; in `slope.png`, at the foot of the hill's
face. In `creatures.png` (kreekin, feral dogs, bears, bandits; the alpha dog and the black bear
larger than the rest), `townsfolk.png` and `avatars.png`, each group's actors face as placed.
In `guard.png`, the guardsman poses at his path's last corner; in `conversation.png`, his
greeting over four options; in `lab_path.png`, the lab's path
actor faces the signpost from the square's corner; in `lab_face.png`, it faces the player who
stopped it on its square; in `lab_fixture.png`, the lab's smith works
at its anvil's west side; in `lab_arena.png`, the arena's actor faces the player it followed; in
`lab_park.png`, the parking actor lies on the double bed, its head at the headboard.
"""

import json
import math
from pathlib import Path

from bevy_remote_driver import Between

from _panoply_driver import (
    SMOKE,
    PanoplyDriver,
    PanoplyStages,
    button,
    move_pointer,
    view_points,
)

BIN = "panoply"
DRIVER = PanoplyDriver
TRANSFORM = "bevy_transform::components::transform::Transform"
GLOBAL_TRANSFORM = "bevy_transform::components::global_transform::GlobalTransform"
MOTION = "panoply_actors::actor_physics::ActorMotion"
RESTING = "panoply_actors::actor_physics::ActorResting"
HELD = "panoply_actors::actor_physics::ActorHeld"
INTENT = "panoply_actors::actor_control::ActorIntent"
TRAVEL = "panoply_actors::actor_travel::TravelTo"
FOOTING = "panoply_actors::actor_bump::ActorFooting"
PLAYER = "bevy_animation::AnimationPlayer"
STATE = "panoply_actors::actor_animation::ActorAnimationState"
PLAY_CLIP = "panoply_actors::actor_animation::PlayClip"
SKELETON = "Actor/HumanoidArmature"
VIEW_READY = "panoply_editor::diagnostics::view_ready::ViewReady"
LOCK_STATE = "panoply_scenery::lock_aspect::LockState"
CONTENTS = "panoply_items::stack::Contents"
HEALTH_STATE = "panoply_actors::health::HealthState"
HEALTH_MAX = "panoply_actors::health::HealthMax"
HEALTH_METER ="panoply_actors::health_meter::HealthMeter"
TEXT = "bevy_ui::widget::text::Text"
WINDOW = "bevy_window::window::Window"
NAME = "bevy_ecs::name::Name"
CURSOR_ICON = "bevy_window::cursor::CursorIcon"
CURSOR_OPTIONS = "bevy_window::window::CursorOptions"
VIEWPORT_INSET = "panoply_core::viewport::ViewportInset"
POINTER_INTERACTION = "bevy_picking::pointer::PointerInteraction"
PLANNED_ROUTE = "panoply_nav::route::PlannedRoute"
NAV_MESH = "panoply_nav::mesh::PrecinctNavMesh"
DEBUG_VIEWS = "panoply_editor::debug_views::DebugViews"
PORTRAIT_FRAMING = "panoply_actors::portrait::PortraitFraming"
PLAYER_AVATAR = "panoply_actors::player_avatar::PlayerAvatar"
PLAYER_TARGET = "panoply_actors::target::PlayerTarget"
BAR_SLOT = "panoply_actors::action_bar::BarSlot"
COMBAT_MODE = "panoply_actors::threat::CombatMode"
COMBAT_CLOCK = "panoply_actors::combat_clock::CombatClock"
RENDER_LAYERS = "bevy_camera::visibility::render_layers::RenderLayers"
# Under the player's spot, `PLAYER_POSITION` in `panoply_actors`.
SPOT = [37.0, 0.0, 47.0]
# South of the small hill whose top is near 41, 74, on flat ground; and over its south face,
# whose ground there is about 1 m up.
HILL_FOOT = [41.0, 0.2, 77.0]
HILL_FACE = [41.0, 2.5, 74.6]
# On flat ground north of a roof tile lying in the playground, whose edge is about 0.1 m high, a
# curb's height; and past it to the south, over the tile.
CURB_FOOT = [34.5, 0.5, 42.0]
OVER_CURB = [34.5, 0.0, 39.5]
# 4 m east of `SPOT`, over the same flat ground W walks on.
TRAVEL_TARGET = [41.0, 0.0, 47.0]
# A metre east of the lip at (31.8, 47.1), past the gravestone west of `SPOT`; due west of it, in
# the hole around (23, 43); and over the empty tile beyond the map's edge.
BRINK = [32.8, 1.0, 47.1]
HOLE = [23.0, 0.0, 47.1]
OFF_THE_MAP = [-5.0, 2.0, 47.0]
# Inside the house in precinct (0, 0), under its upper floor on tier 2, whose cutaway rects cover it.
INSIDE = [53.0, 0.5, 41.0]
# In front of the mossy wall switch at (7.6, 26.4), on a wall facing +z.
SWITCH_STAND = [7.6, 1.0, 27.2]
# In `holm-underground`, the armory's basement: in front of its wall switch at (799.5, 1134.5), on a
# wall facing -z; and the metal door the switch opens.
ARMORY_SWITCH_STAND = [799.5, -1.8, 1133.7]
ARMORY_DOOR = [795.5, -1.98, 1112.5]
# The cottage door at (60.5, 59.5) in precinct (0, 0), on a wall along x, with room to stand clear
# of its swing: south of it, facing it; and in its swing, 0.6 m south of its hinge at (60.9, 59.8),
# which its leaf passes as it opens, and far enough in from the next wall, at x 61, that the prompt's
# probe, 0.1 m to either side, meets only the doorway.
DOOR = [60.5, 0.0, 59.5]
BEFORE_DOOR = [60.5, 0.2, 58.9]
IN_SWING = [60.8, 0.2, 59.2]
# By the hinge, where the navigation mesh does not reach, but for the probe as far in from the next
# wall as `IN_SWING` nearly; in the swing's middle; and by the latch.
SWING_STARTS = [[60.85, 0.2, 59.15], [60.85, 0.2, 58.9], [60.6, 0.2, 59.2], [60.25, 0.2, 59.2]]
# West of the open leaf, which ends near (61.0, 59.4), so facing east faces it.
BESIDE_OPEN_LEAF = [60.4, 0.2, 59.2]
# The iron gate at (39.5, 50.5), on a fence along z: west of its opening, and the fence's line.
BEFORE_GATE = [38.7, 0.2, 51.0]
GATE_LINE_X = 39.5
DOOR_STATE = "panoply_scenery::door_aspect::DoorState"
# The spear trap `proximate-spears` in precinct (0, 0), open floor on its +z side.
SPEARS = [28.5, 0.02, 21.5]
# `playground.guard.test`, in the lair.
GUARD = [7.86, 0.02, 4.6]
# The corners of `playground.path.test`, round him, which his tree travels to in turn.
GUARD_CORNERS = [[5.5, 0.02, 6.5], [10.5, 0.1, 6.5], [10.5, 0.1, 2.5], [5.5, 0.1, 2.5]]
ROUTE_TO = "panoply_actors::actor_route::RouteTo"
TALK = "panoply_actors::talk::Talk"
SPEECH_CARD = "panoply_game_ui::speech::SpeechCard"
INTERACTION_DISABLED = "bevy_ui::interaction_states::InteractionDisabled"
TURN_TO = "panoply_actors::actor_travel::TurnTo"
# The goal lab's path stage, in precinct (0, 3): `lab.path.actor` where it is placed, in a fenced
# pen, the door in the pen's west fence, the last point of `lab.path.square`, by
# `lab.path.signpost`, its second, and the sign; the player in the pen's east side, clear of the
# actor's way to the door, so the camera, following it in play, has the door and most of the
# actor's walk in view.
LAB_ACTOR = "Actor:lab.path.actor"
LAB_PATH_ACTOR = [6.0, 0.0, 212.5]
LAB_DOOR = [2.5, 0.0, 215.5]
LAB_CORNER = [11.5, 0.0, 217.5]
LAB_SECOND = [1.5, 0.0, 207.5]
LAB_THIRD = [11.5, 0.0, 207.5]
LAB_SIGN = [13.66, 0.0, 216.05]
# The offset of `WoodenSignPost`'s collider, its post, from the sign's origin.
SIGN_POST = [-0.3, 0.0, -0.05]
WRITING = "panoply_scenery::writing_aspect::Writing"
LAB_PLAYER = [8.5, 0.2, 214.0]
# The goal lab's wander stage, in precinct (0, 3): `lab.wander.region`, a 16 m square about its
# center, with obstacles inside and its +x +z corner, a 4 m square, fenced off; and the player south
# of it, so the camera, following it in play, has the region in view.
LAB_WANDERER = "Actor:lab.wander.actor"
LAB_REGION = [8.62, 0.0, 238.25]
LAB_REGION_HALF = 8.0
LAB_FENCED = ([12.62, 242.25], [16.62, 246.25])
LAB_WANDER_PLAYER = [8.6, 0.2, 228.5]
DOOR_WORK = "panoply_actors::actor_doors::DoorWork"
LAB_PRECINCT = "Precinct:playground:0:3"
# The goal lab's fixture stage, in precinct (0, 3): `lab.fixture.anvil`, its `use` marks 0.65 m
# west and east of it, and `lab.fixture.smith` placed 5 m west of it; `lab.fixture.cookpot`, and
# `lab.fixture.cook` placed 5 m west of it; and the player just south of the anvil's west mark,
# clear of the smith's way, near enough to walk into it within its 4 s pose.
LAB_SMITH = "Actor:lab.fixture.smith"
LAB_COOK = "Actor:lab.fixture.cook"
LAB_ANVIL = [36.0, 0.0, 212.0]
LAB_ANVIL_WEST = [35.35, 0.0, 212.0]
LAB_COOK_PLACED = [31.0, 0.0, 218.0]
LAB_FIXTURE_PLAYER = [35.35, 0.2, 210.8]
# `lab.fixture.worker` chops at `lab.fixture.worktable`, a `WoodenTableLargeWalnut` turned 90°,
# whose `work` marks, the boards, are 0.6 m either side of its centre along z, and whose `use`
# marks, where a worker stands, are 0.7 m out from them along x on either side; cordon posts close
# its east side, so the worker stands on the west.
LAB_WORKER = "Actor:lab.fixture.worker"
LAB_WORKTABLE = [35.52, 0.0, 225.94]
LAB_WORKTABLE_WORK = ([35.52, 0.0, 225.34], [35.52, 0.0, 226.54])
LAB_WORKTABLE_USE = tuple([x, 0.0, z] for x in (34.82, 36.22) for z in (225.34, 226.54))
# The goal lab's arena, in precinct (0, 3): four pillars at the corners of an 8 m square, and
# `lab.arena.actor` beside `lab.arena.home`, 4 m south of it. The player starts near the actor and
# goes between the pillars, then round the one at +x +z.
LAB_ARENA_ACTOR = "Actor:lab.arena.actor"
LAB_ARENA = [53.5, 0.0, 226.5]
LAB_ARENA_HOME = [53.5, 0.0, 218.5]
LAB_ARENA_PLAYER = [53.5, 0.2, 224.0]
LAB_ARENA_WALK = [[53.5, 0.0, 233.0], [60.5, 0.0, 233.0], [60.5, 0.0, 224.0]]
# The goal lab's park stage, in precinct (0, 3): the seat of `lab.park.chair`, whose table's edge is
# inside the capsule of whoever sits there, and the player south of the stage, out of the way.
LAB_PARKER = "Actor:lab.park.actor"
LAB_PARK = [35.5, 0.0, 203.0]
LAB_CHAIR_SEAT = [33.85, 0.0, 205.09]
LAB_PARK_PLAYER = [36.0, 0.2, 208.5]
PARKING = "panoply_actors::actor_parking::ActorParking"
# `Approach`'s range without one, in `panoply_goals`.
APPROACH_RANGE = 1.5
# How far from a heading an actor faces it, `FACING_DISTANCE` in `panoply_actors`.
FACING_DISTANCE = 0.05
# The Crimson Watch skirmisher in precinct (1, 0), facing +x, the Combatant.
SKIRMISHER = [123.45, 0.0, 16.55]
VISIBILITY = "bevy_camera::visibility::Visibility"
WAIT = {"seconds": 60}
# Seconds after a dialog spawns by which it has opened, with margin (`OPEN_SECS` is 0.18).
OPENED = 0.4
ASSETS = Path(__file__).resolve().parent.parent / "assets"
HOME = "panoply_actors::precinct_actors::HomePrecinct"
FIRST_PRECINCT = "Precinct:playground:0:0"
PRECINCT_SIZE = 64
PARCEL_SIZE = 16
# Where the navigation generator's tests read their input (`NavInput`).
NAV_FIXTURES = Path(__file__).resolve().parent.parent / "crates/panoply_nav/tests/fixtures"
# Groups of precinct actors, a wide variety in a small area each, and the azimuth to see them
# from. The creatures and townsfolk stand in ranks along z, facing +x, so they are seen from
# their front at 45° (facing north-east); the townsfolk do not all fit in the view.
GROUPS = {
    "creatures": ([124.0, 0.0, 22.0], -0.75 * math.pi),
    "townsfolk": ([145.0, 0.0, 6.0], -0.75 * math.pi),
    "avatars": ([8.0, 0.0, 8.0], 0.0),
}
# Trot, the pace W walks at (R17), and walk, S's.
TROT = 3.0
WALK = 1.5
RUN = 5.0


def reload(driver, relative):
    """Writes an asset's own bytes back over it, so the file watcher reloads it, and waits until
    the player's actor has a new body."""
    body = driver.select("Actor/ActorBody")[0]
    path = ASSETS / relative
    path.write_bytes(path.read_bytes())

    def rebuilt():
        bodies = driver.select("Actor/ActorBody")
        return bool(bodies) and bodies[0] != body, lambda: f"the body is still {body}"

    driver.wait(rebuilt, f"{relative} to reload", WAIT)


def flat_distance(a, b):
    return math.hypot(a[0] - b[0], a[2] - b[2])


def longest_wait(track):
    """The furthest the leader went, in m, while the follower stood within 0.05 m of one spot, over
    `track`, a list of (leader, follower) positions. Measured against the leader's way, not a clock,
    a hitch in the game does not count as a stop, nor does one sample that catches a stop too short
    to see."""
    longest = 0.0
    for i, (leader, stood) in enumerate(track):
        went = 0.0
        for now, follower in track[i + 1 :]:
            if flat_distance(stood, follower) > 0.05:
                break
            went += flat_distance(leader, now)
            leader = now
        longest = max(longest, went)
    return longest


def angle_between(a, b):
    """The signed angle from `a` to `b`, in (-π, π], as `actor_control::angle_between`."""
    return (b - a + math.pi) % math.tau - math.pi


def component(driver, selector, type_path):
    """`type_path` on the one entity `selector` matches, as BRP gives it, or None while it has
    none."""
    entity = driver.select(selector)[0]
    result = driver.call(
        "world.get_components", {"entity": entity, "components": [type_path], "strict": False}
    )
    return result["components"].get(type_path)


def place(driver, position):
    """Moves the actor to `position`, falling from there."""
    motion = driver.get("Actor", MOTION)
    motion.update(position=position, previous=position, vertical_speed=0.0, grounded=False)
    driver.set("Actor", MOTION, motion)


stage = PanoplyStages()


def run(driver):
    driver.present("PrimaryCamera")
    # The body scene: its mesh is named for the skin.
    driver.present("Actor/ActorBody/WithTunic", timeout=WAIT)
    driver.present("Actor/ActorFeature/HairPonyTail")
    # Waits for warm-up too, whose instances of the character file have skeletons of their own.
    driver.goto(SPOT, 20.0)
    # The hair's copy of the armature is gone, its mesh bound to the body's bones.
    skeletons = driver.select("Actor/hips")
    assert len(skeletons) == 1, f"{len(skeletons)} skeletons, not one"
    stage.run(driver)
    driver.exits("Escape")


@stage("actors")
def check_precinct_actors(driver):
    """The playground's first precinct places its 14 actors, each where and as it says."""
    precinct = driver.select(FIRST_PRECINCT)[0]

    def homed():
        rows = driver.call(
            "world.query", {"data": {"components": [HOME]}, "filter": {"with": [HOME]}}
        )
        here = [row for row in rows if row["components"][HOME] == precinct]
        return len(here) == 14, lambda: f"{len(here)} of {len(rows)} actors homed there"

    driver.wait(homed, "the first precinct's 14 actors", WAIT)
    # Shekku's exemplar extends another, which gives it its skin.
    driver.present("Actor:Shekku/ActorBody", timeout=WAIT)
    # Standing, the shopkeeper keeps the facing the precinct gives it (125.9°).
    driver.expect("Actor:Shopkeeper", MOTION, {"grounded": True}, timeout=WAIT)
    wait_resting(driver, "Actor:Shopkeeper", True)
    driver.seconds(1)
    facing = driver.get("Actor:Shopkeeper", MOTION)["facing"]
    assert facing == Between(2.18, 2.21), f"shopkeeper facing {facing}"
    # In the next precinct east, `ActorScale` draws the black bear 1.3 times its model's size.
    scale = driver.get("Actor:BlackBear/ActorBody", TRANSFORM)["scale"]
    assert all(s == Between(1.299, 1.301) for s in scale), f"bear scale {scale}"


@stage("movement", SMOKE)
def check_landing(driver):
    """The actor lands, stands still while its idle clip plays, and rests."""
    # Dropped from 2 m over ground level (0), the actor falls, lands, and stays there.
    driver.goto(SPOT, 20.0)
    place(driver, [SPOT[0], 2.0, SPOT[2]])
    driver.expect("Actor", MOTION, {"grounded": True})
    landed = driver.get("Actor", MOTION)
    print(f"landed: {landed}")
    # The controller keeps a 1 cm gap.
    assert landed["position"][1] == Between(0.0, 0.05), f"not on the ground: {landed}"
    # Standing, the actor stays put while its idle clip shifts its weight from foot to foot,
    # which moves the hips, and the sword, which hangs from the right hand's bone.
    driver.present("Actor/HumanoidArmature/hips")
    driver.present("weapon.R/WieldedModel/Broadsword")
    hips = driver.get("Actor/hips", TRANSFORM)
    sword = driver.get("weapon.R/WieldedModel", GLOBAL_TRANSFORM)
    driver.seconds(0.5)
    later = driver.get("Actor", MOTION)
    assert later["position"] == landed["position"], f"moved: {landed} to {later}"
    assert driver.get("Actor/hips", TRANSFORM) != hips, f"the hips did not move: {hips}"
    after = driver.get("weapon.R/WieldedModel", GLOBAL_TRANSFORM)
    assert after != sword, f"the sword did not move: {sword}"
    # Standing, it rests: the controller no longer moves it.
    wait_resting(driver, "Actor", True)
    driver.screenshot("actor")


@stage("movement", SMOKE)
def check_movement(driver):
    """The movement keys, slopes, curbs, falls, travel and Go To, and being put back after a fall
    into a hole or off the map."""
    # In editing, W moves the free camera, not the actor.
    driver.goto(SPOT, 20.0, azimuth=math.pi / 2)
    place(driver, SPOT)
    driver.expect("Actor", MOTION, {"grounded": True})
    start = driver.get("Actor", MOTION)["position"]
    driver.key("KeyW", hold=10)
    driver.frames(5)
    view = driver.get_resource(VIEW_READY, at="position")
    assert flat_distance(view, SPOT) > 0.5, f"W did not move the view: {view}"
    assert driver.get("Actor", MOTION)["position"] == start, "W moved the actor in editing"

    # In play, with the camera facing +x, W turns the actor from +z to +x and walks it there, and
    # the camera follows again (`goto` left it).
    driver.goto(SPOT, 20.0, azimuth=math.pi / 2)
    driver.mode("Play")
    driver.press("KeyW")
    driver.seconds(1.5)
    # A trot is a fast walk, its clip at its nominal rate.
    expect_gait(driver, "WalkFast", 1.0)
    driver.seconds(0.5)
    driver.release("KeyW")
    driver.frames(5)
    walked = driver.get("Actor", MOTION)
    print(f"walked: {walked}")
    assert walked["facing"] == Between(math.pi / 2 - 0.01, math.pi / 2 + 0.01), f"facing {walked}"
    # The turn takes about 0.3 s of the 2, along a curve; the steps between press and release
    # add a little to the 2.
    assert walked["position"][0] - start[0] == Between(4.0, 2.3 * TROT), f"{start} to {walked}"
    assert walked["position"][2] - start[2] == Between(0.0, 1.0), f"{start} to {walked}"
    assert walked["grounded"], f"not grounded: {walked}"
    # The camera trails the actor and catches up once it stops, to within its slack (0.25 m).
    view_reaches(driver, walked["position"])

    driver.screenshot("walked")

    # S backs the actor toward the camera at a walk, still facing away from it.
    driver.press("KeyS")
    driver.seconds(0.7)
    # The walk, played backward.
    expect_gait(driver, "Walk", -1.0)
    driver.seconds(0.3)
    driver.release("KeyS")
    driver.frames(5)
    backed = driver.get("Actor", MOTION)
    print(f"backed: {backed}")
    assert abs(backed["facing"] - walked["facing"]) < 1e-3, f"turned: {backed}"
    assert backed["position"][0] < walked["position"][0], f"not backward: {backed}"
    back = flat_distance(walked["position"], backed["position"])
    assert back == Between(0.5 * WALK, 1.2 * WALK), f"backed {back} m: {backed}"
    assert driver.get("Actor", INTENT)["speed"] == 0.0, "still moving with no key held"

    # With the camera turned to face the actor, W turns it where it stands, about 0.4 s, until it
    # faces within 60° of away from the camera, and only then walks.
    driver.mode("Edit")
    driver.goto(backed["position"], 20.0, azimuth=-math.pi / 2)
    driver.mode("Play")
    driver.press("KeyW")
    samples = []
    for _ in range(20):
        samples.append(driver.get("Actor", MOTION))
        driver.seconds(0.05)
    driver.release("KeyW")
    driver.frames(5)
    turning = [m for m in samples if abs(angle_between(m["facing"], -math.pi / 2)) > math.pi / 3]
    assert len(turning) >= 4, f"did not turn first: {samples}"
    for motion in turning:
        moved = flat_distance(motion["position"], backed["position"])
        assert moved < 1e-3, f"moved {moved} m while turning: {motion}"
    assert flat_distance(samples[-1]["position"], backed["position"]) > 0.5, f"stuck: {samples}"

    # The hill's south face rises from about 0.1 at z 75 to 1.8 at z 74, too steep to walk up
    # (R24): W toward it stops the actor at its foot, where it plays its blocked state (R22).
    place(driver, HILL_FOOT)
    driver.mode("Edit")
    driver.goto(HILL_FOOT, 20.0, azimuth=math.pi)
    driver.mode("Play")
    driver.press("KeyW")
    highest = -math.inf
    for _ in range(8):
        driver.seconds(0.25)
        highest = max(highest, driver.get("Actor", MOTION)["position"][1])
    blocked = driver.get(SKELETON, STATE)
    # Blocked over a second, as long as a route waits before it replans (R22), though the actor
    # climbs a little and slides back: 64 ticks a second.
    stalled = driver.get("Actor", MOTION)["stalled_ticks"]
    driver.release("KeyW")
    driver.frames(5)
    foot = driver.get("Actor", MOTION)
    print(f"at the hill: {foot}, highest {highest:.2f}")
    assert highest < 0.6, f"climbed the slope to {highest}: {foot}"
    assert foot["position"][2] == Between(74.0, 76.0), f"not stopped at the slope: {foot}"
    assert blocked == "Blocked", f"{blocked} at the slope, not blocked"
    assert stalled > 64, f"blocked for only {stalled} ticks at the slope"
    driver.screenshot("slope")

    # Dropped onto the face, the actor slides down it rather than standing there.
    place(driver, HILL_FACE)

    def slid():
        motion = driver.get("Actor", MOTION)
        down = motion["position"][1] < 0.3 and motion["position"][2] > HILL_FACE[2]
        return down, lambda: f"stayed on the slope: {motion}"

    driver.wait(slid, "the actor to slide down the face", {"seconds": 2})
    print(f"slid: {driver.get('Actor', MOTION)}")

    # Sent south into the roof tile, the actor steps up onto its edge (R105) and goes on, rather
    # than stopping at it as at a wall.
    place(driver, CURB_FOOT)
    driver.expect("Actor", MOTION, {"grounded": True})
    floor = driver.get("Actor", MOTION)["position"][1]
    driver.set("Actor", TRAVEL, {"waypoints": [OVER_CURB], "speed": WALK})
    highest = -math.inf

    def crossed():
        nonlocal highest
        highest = max(highest, driver.get("Actor", MOTION)["position"][1])
        return travelling(driver)

    driver.wait(crossed, "the actor to cross the roof tile", {"seconds": 5})
    over = driver.get("Actor", MOTION)
    print(f"over the curb: {over}, from {floor:.2f} up to {highest:.2f}")
    assert highest - floor > 0.08, f"never stepped up: from {floor} up to {highest}"
    assert flat_distance(over["position"], OVER_CURB) < 0.1, f"stopped at the curb: {over}"

    # Dropped from 3 m, the actor falls, lands on touchdown, and stands once the landing ends.
    place(driver, [SPOT[0], 3.0, SPOT[2]])
    driver.mode("Edit")
    driver.goto(SPOT, 20.0)
    states = []
    for _ in range(30):
        states.append(driver.get(SKELETON, STATE))
        if "Landing" in states and states[-1] == "Stand":
            break
        driver.seconds(0.1)
    print(f"states in the fall: {states}")
    seen = [state for i, state in enumerate(states) if i == 0 or states[i - 1] != state]
    assert seen[-3:] == ["Falling", "Landing", "Stand"], f"not fall, land, stand: {states}"

    # Travel to a point 4 m to the actor's side: it turns there, walks, and stops on the point.
    # Resting until then, it wakes when sent.
    driver.expect("Actor", MOTION, {"grounded": True})
    wait_resting(driver, "Actor", True)
    driver.set("Actor", TRAVEL, {"waypoints": [TRAVEL_TARGET], "speed": TROT})
    wait_resting(driver, "Actor", False)
    driver.wait(lambda: travelling(driver), "the actor to finish travelling", {"seconds": 5})
    arrived = driver.get("Actor", MOTION)
    print(f"arrived: {arrived}")
    assert flat_distance(arrived["position"], TRAVEL_TARGET) < 0.06, f"missed: {arrived}"
    # It faces the bearing to the target, which swings as millimetres of sideways offset matter
    # more near it.
    assert arrived["facing"] == Between(math.pi / 2 - 0.15, math.pi / 2 + 0.15), f"{arrived}"
    # Stopped, it crossfades back to standing.
    driver.seconds(0.5)
    expect_gait(driver, "Stand")

    # Travel back at a run: the actor turns on the spot toward the target behind it (about 0.3
    # s), then runs, the run clip at its nominal rate. Checked by eye in `run.png`: a running
    # stride, not a walk. The speed ramps up as the actor turns toward the target; the
    # screenshot, which takes about 2 s while the actor runs on to it, waits for a sample at the
    # nominal rate, so the rate check never loses its sample to it.
    driver.set("Actor", TRAVEL, {"waypoints": [SPOT], "speed": RUN})
    gaits = []
    shot = False
    while not travelling(driver)[0]:
        gaits.append(gait(driver))
        state, speed = gaits[-1]
        if not shot and state == "Run" and speed == Between(0.9, 1.1):
            driver.screenshot("run")
            shot = True
        driver.seconds(0.1)
    print(f"gaits on the way: {gaits}")
    states = [state for state, _ in gaits]
    assert "Turn" in states and "Run" in states, f"did not turn, then run: {gaits}"
    assert states.index("Turn") < states.index("Run"), f"did not turn on the spot first: {gaits}"
    running = [speed for state, speed in gaits if state == "Run"]
    assert running, f"never ran: {gaits}"
    assert max(running) == Between(0.9, 1.1), f"run clip not at its nominal rate: {gaits}"

    # In play, Up pre-empts travel as W does: it ends short of its target.
    driver.mode("Play")
    driver.set("Actor", TRAVEL, {"waypoints": [TRAVEL_TARGET], "speed": WALK})
    driver.seconds(0.5)
    driver.key("ArrowUp", hold=10)
    driver.wait(lambda: travelling(driver), "Up to end the travel", {"seconds": 1})
    driver.frames(5)
    stopped = driver.get("Actor", MOTION)
    assert flat_distance(stopped["position"], TRAVEL_TARGET) > 2.0, f"travelled on: {stopped}"

    # In play, Go To moves the actor, which lands there, and the view follows it.
    driver.goto(TRAVEL_TARGET, 20.0, wait=False)

    # Until the ground there is ready, the actor has no `ActorMotion`.
    def landed_there():
        entity = driver.select("Actor")[0]
        found = driver.call(
            "world.get_components", {"entity": entity, "components": [MOTION], "strict": False}
        )["components"]
        motion = found.get(MOTION)
        there = motion is not None and flat_distance(motion["position"], TRAVEL_TARGET) < 0.1
        return there and motion["grounded"], lambda: f"{motion}"

    driver.wait(landed_there, "the actor to land at the Go To", {"seconds": 5})
    moved = driver.get("Actor", MOTION)
    print(f"went to: {moved}")
    assert flat_distance(moved["position"], TRAVEL_TARGET) < 0.1, f"not moved there: {moved}"
    view_reaches(driver, moved["position"])
    driver.mode("Edit")

    # Walked west over the lip, the actor falls into the playground's hole with
    # nothing under it, and is put back where it last stood, at the lip, its fall stopped (R27).
    place(driver, BRINK)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.set("Actor", TRAVEL, {"waypoints": [HOLE], "speed": TROT})
    fell = wait_fallen(driver)
    entity = driver.select("Actor")[0]
    driver.call("world.remove_components", {"entity": entity, "components": [TRAVEL]})
    lip = wait_put_back(driver)
    print(f"fell into the hole: {fell}; put back: {lip}")
    assert lip["position"][0] == Between(29.0, 33.0), f"not back at the lip: {lip}"
    assert lip["position"] == lip["last_stood"], f"not where it last stood: {lip}"

    # Dropped past the map's edge, where the playground has no ground, it is put back at the lip.
    place(driver, OFF_THE_MAP)
    fell = wait_fallen(driver)
    back = wait_put_back(driver)
    print(f"fell off the map: {fell}; put back: {back}")
    assert flat_distance(back["position"], lip["position"]) < 0.1, f"not at the lip: {back}"


def capture_nav_input(driver, x, z):
    """Writes the navigation input of the playground's precinct (`x`, `z`) to its fixture in
    `panoply_nav`, once the precinct and its 16 parcels have loaded, and returns its counts."""
    center = [(x + 0.5) * PRECINCT_SIZE, 0.0, (z + 0.5) * PRECINCT_SIZE]
    driver.goto(center, 40.0)
    side = PRECINCT_SIZE // PARCEL_SIZE
    parcels = {(x * side + i, z * side + j) for i in range(side) for j in range(side)}

    def loaded():
        survey = driver.readiness()
        ready = {
            (p["x"], p["z"])
            for p in survey["parcels"]
            if p["realm"] == "playground" and not p["pending"]
        }
        precinct = [
            p
            for p in survey["precincts"]
            if p["realm"] == "playground" and (p["x"], p["z"]) == (x, z) and not p["pending"]
        ]
        return parcels <= ready and bool(precinct), lambda: f"parcels {parcels - ready} pending"

    driver.wait(loaded, f"precinct ({x}, {z}) and its parcels to load", WAIT)
    path = NAV_FIXTURES / f"playground-{x}-{z}.msgpack"
    params = {"realm": "playground", "x": x, "z": z, "path": str(path)}
    counts = driver.call("panoply.nav_input", params)
    print(f"navigation input of ({x}, {z}): {counts}")
    return counts


def prompt(driver):
    """The prompt as one line, the keycap's key in brackets: `[E] Open`."""
    key = driver.get("InteractionPromptKey", TEXT)
    caption = driver.get("InteractionPromptCaption", TEXT)
    return f"[{key}] {caption}" if key else caption


def in_combat(driver):
    """Whether combat has started (`CombatMode`)."""
    value = driver.get_resource(COMBAT_MODE)
    return value[0] if isinstance(value, list) else value


def target(driver):
    """The player's target (`PlayerTarget`), an entity, or None."""
    value = driver.get_resource(PLAYER_TARGET)
    value = value[0] if isinstance(value, list) else value
    if isinstance(value, dict):
        value = value.get("Some")
    return value


def hover(driver, window, scale, point):
    """Moves the pointer to `point`, in logical pixels, and returns what it picks first, or None."""
    move_pointer(driver, window, scale, point)
    rows = driver.call(
        "world.query",
        {
            "data": {"components": [POINTER_INTERACTION]},
            "filter": {"with": [POINTER_INTERACTION]},
        },
    )
    hits = rows[0]["components"][POINTER_INTERACTION]["sorted_entities"]
    return hits[0][0] if hits else None


def pick_point(driver, window, scale, entity, point):
    """A point in the window, in logical pixels, where the pointer picks `entity`: where `point`,
    a world point on it, shows (`panoply.screen_point`), or the nearest of a few around it, for a
    point on its silhouette's edge."""
    x, y = driver.call("panoply.screen_point", {"point": point})
    near = range(-50, 51, 25)
    spots = sorted(((dx, dy) for dx in near for dy in near), key=lambda s: abs(s[0]) + abs(s[1]))
    seen = set()
    for dx, dy in spots:
        over = hover(driver, window, scale, (x + dx, y + dy))
        if over == entity:
            return (x + dx, y + dy)
        seen.add(str(over))
    raise AssertionError(f"{entity} not picked about ({x:.0f}, {y:.0f}); over {seen}")


def point_at(driver, actor):
    """Moves the pointer onto `actor`, at its middle, a metre above its feet. Returns the window."""
    window, scale, _, _ = view_points(driver)
    feet = driver.call("world.get_components", {"entity": actor, "components": [MOTION]})[
        "components"
    ][MOTION]["position"]
    pick_point(driver, window, scale, actor, [feet[0], feet[1] + 1.0, feet[2]])
    return window


def click_actor(driver, actor):
    """Clicks `actor`, at its middle."""
    window = point_at(driver, actor)
    button(driver, window, "Pressed")
    button(driver, window, "Released")


def click_scenery(driver, row, height=1.0):
    """Clicks the fixture or wall of `row`, a query's row with its `GLOBAL_TRANSFORM`, `height` m
    above its origin."""
    window, scale, _, _ = view_points(driver)
    base = row["components"][GLOBAL_TRANSFORM][9:]
    pick_point(driver, window, scale, row["entity"], [base[0], base[1] + height, base[2]])
    button(driver, window, "Pressed")
    button(driver, window, "Released")


def check_cursor(driver, chest):
    """In play, the pointer picks the chest, and the backstop off it; in the editor, neither, but
    the ground's parcel, with the system cursor. BRP cannot read a custom cursor, which holds an
    image handle: which one shows is checked by eye. Returns a function that moves the pointer
    back over the chest and returns what it is over."""
    row = driver.call(
        "world.query", {"data": {"components": [WINDOW, CURSOR_ICON]}, "filter": {"with": [WINDOW]}}
    )[0]
    window, resolution = row["entity"], row["components"][WINDOW]["resolution"]
    scale = resolution["scale_factor_override"] or resolution["scale_factor"]
    inset = driver.get_resource(VIEWPORT_INSET)
    width = resolution["physical_width"] / scale - inset["left"] - inset["right"]
    height = resolution["physical_height"] / scale - inset["top"] - inset["bottom"]
    middle = (inset["left"] + width / 2, inset["top"] + height / 2)

    def hover_at(x, y):
        return hover(driver, window, scale, (x, y))

    backstop = driver.select("WorldBackstop")[0]
    base = driver.call("world.get_components", {"entity": chest, "components": [GLOBAL_TRANSFORM]})[
        "components"
    ][GLOBAL_TRANSFORM][9:]
    # Its lid's height, about.
    found = pick_point(driver, window, scale, chest, [base[0], base[1] + 0.4, base[2]])
    over = hover_at(inset["left"] + 40, inset["top"] + height - 40)
    assert over == backstop, f"over {over}, not the backstop {backstop}"

    def cursor_visible():
        return driver.call(
            "world.get_components", {"entity": window, "components": [CURSOR_OPTIONS]}
        )["components"][CURSOR_OPTIONS]["visible"]

    assert cursor_visible(), "the cursor hid while moving"
    # It hides after a second at rest (`CURSOR_IDLE_SECONDS`).
    driver.wait(
        lambda: (not cursor_visible(), lambda: "still visible"),
        "the cursor to hide at rest",
        {"seconds": 2},
    )
    hover_at(inset["left"] + 50, inset["top"] + height - 40)
    assert cursor_visible(), "the cursor did not return on moving"
    driver.mode("Edit")
    driver.frames(5)
    # In the editor the game's picking is off: the pointer is over the ground's parcel, which the
    # editor picks, not the chest.
    over = hover_at(middle[0], middle[1])
    name = driver.call("world.get_components", {"entity": over, "components": [NAME]})
    assert name["components"][NAME].startswith("Parcel:"), f"over {name} in the editor"
    icon = driver.call("world.get_components", {"entity": window, "components": [CURSOR_ICON]})
    assert "Custom" not in icon["components"][CURSOR_ICON], f"the game's cursor: {icon}"
    driver.mode("Play")
    driver.frames(5)
    return lambda: hover_at(*found)


def expect_reach(driver):
    """The player plays the reach of opening or shutting something, `StandPoint`."""
    play = component(driver, "Actor", PLAY_CLIP)
    assert play and play["clip"] == "StandPoint", f"no reach: {play}"


def open_lunch_chest(driver):
    """Part of `check_free_lunch`, which needs the lunch untaken.
    Facing the sarcophagus in precinct (0, 0) that holds a pelt and a lunch, the prompt offers
    Open, and E opens it, reaching for it, and shows what it holds on the container screen. A
    click on the lunch's row takes it into the player's inventory, focus stays on the pelt's, and
    Enter takes that, which empties it and closes the screen. The actor goes back to its idle once
    the reach has played; the prompt offers Close, and E shuts it. Locked, it offers nothing: no
    prompt, E leaves it shut, and the pointer is not over it. Walking away clears the prompt.
    Whether it is open is scripted state, which the remote protocol cannot read, so the prompts
    tell it, and the container is found by its `Lock` and its `Contents`. Checked by eye in
    `chest_shut.png`: the prompt leads with the open chest's icon, as BRP cannot read an image
    handle; in `container_screen.png`: the stone frame, its name on the plate beside the close
    button, the two rows by name on the panel, the first highlighted; and in
    `chest_open.png`: the lid raised."""
    rows = driver.call(
        "world.query",
        {
            "data": {"components": [LOCK_STATE, GLOBAL_TRANSFORM]},
            "filter": {"with": [LOCK_STATE, CONTENTS]},
        },
    )
    assert rows, "no container holding anything near the player"

    def translation(row):
        # An affine: three axes, then the translation.
        return row["components"][GLOBAL_TRANSFORM][9:]

    row = min(rows, key=lambda row: flat_distance(translation(row), SPOT))
    chest, center = row["entity"], translation(row)
    # West of it, facing east (+x), inside the entry's 1 m.
    stand = [center[0] - 0.8, center[1] + 0.2, center[2]]
    driver.goto(stand, 8.0)
    place(driver, stand)
    driver.expect("Actor", MOTION, {"grounded": True})
    motion = driver.get("Actor", MOTION)
    motion.update(facing=math.pi / 2)
    driver.set("Actor", MOTION, motion)
    driver.mode("Play")
    driver.frames(5)
    print(f"chest at {center}, actor {driver.get('Actor', MOTION)}")
    assert prompt(driver) == "[E] Open", f"prompt {prompt(driver)!r}"
    driver.screenshot("chest_shut")
    over_chest = check_cursor(driver, chest)

    def lock(locked):
        driver.call(
            "world.insert_components",
            {"entity": chest, "components": {LOCK_STATE: {"locked": locked}}},
        )
        driver.frames(5)

    carried = len(component(driver, "Actor", CONTENTS))
    driver.key("KeyE")
    expect_reach(driver)
    driver.present("ContainerScreen")
    driver.seconds(OPENED)
    driver.screenshot("container_screen")
    driver.click("ContainerScreen/Guardsman's Lunch")
    driver.absent("ContainerScreen/Guardsman's Lunch")
    driver.key("Enter")
    driver.absent("ContainerScreen")
    held = len(component(driver, "Actor", CONTENTS))
    assert held == carried + 2, f"the player holds {held} entries, not {carried} and the two taken"
    driver.frames(5)
    assert prompt(driver) == "[E] Close", f"E did not open it: prompt {prompt(driver)!r}"
    # The sarcophagus's lid clip, `OpenLid2`, runs 1.25 s.
    driver.seconds(1.25)
    driver.screenshot("chest_open")

    def reached():
        play = component(driver, "Actor", PLAY_CLIP)
        return play is None, lambda: f"still playing {play}"

    # The reach is held 1 s (`GESTURE_HOLD`).
    driver.wait(reached, "the reach to end", {"seconds": 3})
    driver.key("KeyE")
    driver.frames(5)
    assert prompt(driver) == "[E] Open", f"E did not shut it: prompt {prompt(driver)!r}"

    lock(True)
    assert prompt(driver) == "", f"prompt {prompt(driver)!r} on the locked chest"
    driver.key("KeyE")
    driver.frames(5)
    assert over_chest() != chest, "the pointer picked the locked chest"
    lock(False)
    # Open, not Close: E left the locked chest shut.
    assert prompt(driver) == "[E] Open", f"prompt {prompt(driver)!r} on the unlocked chest"
    assert over_chest() == chest, "the pointer did not pick the unlocked chest"

    # Along the row of sarcophagi (+z), since west faces the next one.
    motion = driver.get("Actor", MOTION)
    motion.update(facing=0.0)
    driver.set("Actor", MOTION, motion)
    driver.frames(5)
    assert prompt(driver) == "", f"prompt not cleared: {prompt(driver)!r}"
    driver.mode("Edit")


def stand_facing(driver, position, facing):
    """Puts the actor at `position`, landed, facing `facing` (radians; 0 is +z)."""
    place(driver, position)
    driver.expect("Actor", MOTION, {"grounded": True})
    motion = driver.get("Actor", MOTION)
    motion.update(facing=facing)
    driver.set("Actor", MOTION, motion)
    driver.frames(5)


@stage("interaction")
def check_door(driver):
    """The cottage door's leaf is solid: W into it does not pass. Facing it, the prompt
    offers Open; from within the leaf's swing, E has the player step out to the use mark, then
    writes its native `DoorState`, reaching, and offers Close, and the leaf does not touch them. An
    actor resting in the swing as it opens otherwise is woken and pushed clear, by under a metre and
    still on its feet, not thrown as faery's unsticking threw it. E shuts it. A click on the iron gate from out of reach
    walks the player to it, and they open it, reaching, and walk through. Checked by eye in `door_shut.png`, `door_open.png` and `gate_open.png`."""
    rows = driver.call(
        "world.query",
        {
            "data": {"components": [DOOR_STATE, GLOBAL_TRANSFORM]},
            "filter": {"with": [DOOR_STATE]},
        },
    )
    door = min(rows, key=lambda row: flat_distance(row["components"][GLOBAL_TRANSFORM][9:], DOOR))
    door = door["entity"]

    def is_open():
        return driver.call("world.get_components", {"entity": door, "components": [DOOR_STATE]})[
            "components"
        ][DOOR_STATE]["open"]

    def set_open(value):
        driver.call(
            "world.insert_components",
            {"entity": door, "components": {DOOR_STATE: {"open": value}}},
        )

    driver.goto(DOOR, 8.0, azimuth=0.0)
    # Before play, whose camera turns to the facing of an actor it finds far off.
    stand_facing(driver, BEFORE_DOOR, 0.0)
    driver.mode("Play")
    driver.press("KeyW")
    driver.seconds(1.5)
    driver.release("KeyW")
    driver.frames(5)
    pressed = driver.get("Actor", MOTION)["position"]
    print(f"pressed against the door: {pressed}")
    assert pressed[2] < DOOR[2] + 0.25, f"walked through the shut door to {pressed}"
    assert prompt(driver) == "[E] Open", f"prompt {prompt(driver)!r} at the door"
    driver.screenshot("door_shut")

    stand_facing(driver, IN_SWING, 0.0)
    wait_resting(driver, "Actor", True)
    stood = driver.get("Actor", MOTION)["position"]
    assert prompt(driver) == "[E] Open", f"prompt {prompt(driver)!r} in the swing"
    driver.key("KeyE")
    driver.wait(
        lambda: (is_open(), lambda: f"shut, the player at {driver.get('Actor', MOTION)}"),
        "the player to step out of the swing and open the door",
        {"seconds": 3},
    )
    expect_reach(driver)
    driver.frames(5)
    assert prompt(driver) == "[E] Close", f"prompt {prompt(driver)!r} on the open door"
    stepped = driver.get("Actor", MOTION)["position"]
    # The transition waits 0.5 s; `OpenDoor` runs 1.25 s.
    driver.seconds(2.0)
    after = driver.get("Actor", MOTION)["position"]
    print(f"from the swing: {stood} to {stepped}, and {after} once the door is open")
    assert flat_distance(stood, stepped) > 0.3, f"opened it from {stepped}, in the swing"
    moved = flat_distance(stepped, after)
    assert moved < 0.02, f"the leaf moved the player {moved} m, from {stepped}"
    driver.screenshot("door_open")
    # From all over the swing they step to the mark facing the door, never turning to walk.
    turned_away = []
    for start in SWING_STARTS:
        set_open(False)
        driver.seconds(1.5)
        stand_facing(driver, start, 0.0)
        assert prompt(driver) == "[E] Open", f"prompt {prompt(driver)!r} at {start}"
        driver.key("KeyE")
        turned, path = 0.0, []
        for _ in range(90):
            motion = driver.get("Actor", MOTION)
            turned = max(turned, abs(angle_between(motion["facing"], 0.0)))
            path.append([round(motion["position"][i], 2) for i in (0, 2)])
            if is_open():
                break
            driver.frames(2)
        print(f"step from {start}: turned {math.degrees(turned):.0f} degrees, by {path[::4]}")
        assert is_open(), f"never opened it from {start}"
        if turned > math.radians(60):
            turned_away.append(start)
    assert not turned_away, f"turned away from the door on the way from {turned_away}"
    # In the swing as it opens again, by no act of the actor's, it is woken and pushed clear.
    set_open(False)
    driver.seconds(1.5)
    stand_facing(driver, IN_SWING, 0.0)
    wait_resting(driver, "Actor", True)
    set_open(True)
    driver.seconds(2.0)
    swept = driver.get("Actor", MOTION)
    print(f"in the swing: {stood} to {swept}")
    moved = flat_distance(stood, swept["position"])
    assert moved == Between(0.05, 1.0), f"the leaf moved the actor {moved} m: {swept}"
    assert swept["grounded"], f"thrown off its feet: {swept}"
    # Open, the doorway is empty: facing the open leaf, east of it, offers Close.
    stand_facing(driver, BESIDE_OPEN_LEAF, math.pi / 2)
    assert prompt(driver) == "[E] Close", f"prompt {prompt(driver)!r} at the open door"
    driver.key("KeyE")
    driver.wait(
        lambda: (not is_open(), lambda: f"open, the player at {driver.get('Actor', MOTION)}"),
        "the player to shut the door",
        {"seconds": 3},
    )
    driver.seconds(1.5)

    driver.mode("Edit")
    driver.goto(BEFORE_GATE, 8.0, azimuth=math.pi / 2)
    driver.wait(
        lambda: (component(driver, FIRST_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh at the gate",
        {"seconds": 30},
    )
    gate = min(
        rows, key=lambda row: flat_distance(row["components"][GLOBAL_TRANSFORM][9:], BEFORE_GATE)
    )
    # Before play, as at the door, so that W walks straight through.
    stand_facing(driver, [BEFORE_GATE[0] - 2.0, *BEFORE_GATE[1:]], math.pi / 2)
    driver.mode("Play")
    driver.frames(5)
    assert prompt(driver) == "", f"prompt {prompt(driver)!r} short of the gate"
    click_scenery(driver, gate)
    driver.wait(
        lambda: (
            driver.call(
                "world.get_components", {"entity": gate["entity"], "components": [DOOR_STATE]}
            )["components"][DOOR_STATE]["open"],
            lambda: f"shut, the player at {driver.get('Actor', MOTION)}",
        ),
        "the player to walk to the gate they clicked and open it",
        {"seconds": 5},
    )
    expect_reach(driver)
    # The transition waits 0.5 s; the gate's clips run 1.25 s.
    driver.seconds(2.0)
    driver.screenshot("gate_open")
    driver.press("KeyW")
    driver.seconds(1.0)
    driver.release("KeyW")
    driver.frames(5)
    through = driver.get("Actor", MOTION)["position"]
    print(f"through the gate to {through}")
    assert through[0] > GATE_LINE_X + 0.5, f"did not pass the open gate: {through}"
    driver.mode("Edit")


@stage("interaction")
def check_switch(driver):
    """Facing the mossy wall switch in precinct (0, 0), whose `ToggleSwitch` declares Use, the
    prompt offers Use, and E throws the switch, whose animation's `when` reads the state Use
    writes (`self.toggle_switch.on`); E again throws it back, and Use is still offered. Checked by
    eye in `switch_off.png` and `switch_on.png`: the actor faces the switch, and the lever moved."""
    driver.goto(SWITCH_STAND, 8.0)
    place(driver, SWITCH_STAND)
    driver.expect("Actor", MOTION, {"grounded": True})
    motion = driver.get("Actor", MOTION)
    # Facing -z, toward the wall.
    motion.update(facing=math.pi)
    driver.set("Actor", MOTION, motion)
    driver.mode("Play")
    driver.frames(5)
    print(f"at the switch, actor {driver.get('Actor', MOTION)}")
    driver.screenshot("switch_off")
    assert prompt(driver) == "[E] Use", f"prompt {prompt(driver)!r} at the switch"
    driver.key("KeyE")
    # Long enough for the lever's clip, `ToggleAction2`.
    driver.seconds(1.0)
    driver.screenshot("switch_on")
    assert prompt(driver) == "[E] Use", f"prompt {prompt(driver)!r} after using the switch"
    driver.key("KeyE")
    driver.seconds(1.0)
    assert prompt(driver) == "[E] Use", f"prompt {prompt(driver)!r} after using it again"
    driver.mode("Edit")


@stage("interaction")
def check_switched_door(driver):
    """In the armory's basement, E at the wall switch opens the metal door across the room, whose
    `SignalInput` is bound to the switch's `on`, and E again shuts it."""

    def take_player(position, distance, realm):
        # In play, Go To takes the player along, into another realm too. The view follows the
        # player, so `goto`'s own wait, for a view just at the spot, would not end.
        driver.goto(position, distance, realm=realm, wait=False)

        def there():
            ready = driver.get_resource(VIEW_READY)
            motion = component(driver, "Actor", MOTION)
            arrived = (
                ready["ready"]
                and ready["realm"] == realm
                and motion is not None
                and motion["grounded"]
                and flat_distance(motion["position"], position) < 0.5
            )
            return arrived, lambda: f"the view {ready}, the player {motion}"

        driver.wait(there, f"the player to stand at {realm} {position}", WAIT)

    driver.mode("Play")
    take_player(ARMORY_SWITCH_STAND, 8.0, "holm-underground")
    rows = driver.call(
        "world.query",
        {
            "data": {"components": [DOOR_STATE, GLOBAL_TRANSFORM]},
            "filter": {"with": [DOOR_STATE]},
        },
    )
    doors = [
        row["entity"]
        for row in rows
        if flat_distance(row["components"][GLOBAL_TRANSFORM][9:], ARMORY_DOOR) < 0.1
    ]
    assert len(doors) == 1, f"{len(doors)} doors at {ARMORY_DOOR}"
    stand_facing(driver, ARMORY_SWITCH_STAND, 0.0)
    for expected in (True, False):
        assert door_open(driver, doors[0]) != expected, f"door open {not expected} too soon"
        assert prompt(driver) == "[E] Use", f"prompt {prompt(driver)!r} at the armory's switch"
        driver.key("KeyE")
        driver.wait(
            lambda: (door_open(driver, doors[0]) == expected, f"still not {expected}"),
            f"the switch to make the metal door's open {expected}",
            {"seconds": 5},
        )
        driver.seconds(1.0)
    # Back to the realm the other stages expect the player in.
    take_player(SPOT, 20.0, "playground")
    driver.mode("Edit")


@stage("combat")
def check_combatant(driver):
    """Facing the Crimson Watch skirmisher, whose `Combatant` requires `Health`, attached at its
    defaults (40), the prompt offers Target, Tab goes round the combatants near the player
    (`check_tab`), and a click on it targets it without attacking, the
    ring under it shown and its portrait beside the player's, each with a health gauge, the
    player's following their health down; the prompt then offers Attack, and the action bar shows,
    its Strike usable, but combat has not started, so Escape takes the bar away with the target, and
    E targets it again. Each blow deals 10, plays out for a beat and provokes it, so the first starts combat: the bar's 1
    key, from out of reach, which walks the player to it first, after which Escape lets go of the
    target but the bar stays, and a click targets it again;
    a click on Strike; a second click on it; then E, from beside it; each pulsing Strike. At zero it is dead, its threat gone with it, so
    combat ends: no prompt, no target, no ring or portrait, no bar, and it plays dying, then dead,
    held. X shows the bar with its slots grayed, and X again hides it. Under the pointer
    its name stands over it, and from the first blow until it is dead, a health bar. Leaving play
    takes the player's portrait and the bar away. Checked by eye in `target_portrait.png`: the player
    in a tan halo top left, turned right, the skirmisher in a slate halo top right, turned left, each
    named; in `health_gauge.png`: on each halo, behind the head, a round gauge of red liquid in
    waves, the player's 0.4 full and the skirmisher's full; in `health_bar.png`: over the skirmisher
    its name, and under that a bowed bar half full of red; in `action_bar.png`: bottom center, over
    the prompt, three gold-rimmed red squares between gold caps, numbered 1 to 3 in their corners: a
    swinging sword, raised a little, swollen and glowing gold as it pulses, then the guard and the
    dodge; in `action_bar_grayed.png`: the same squares gray; and in
    `dead.png`: the skirmisher lies where it stood."""
    # East of it, in front, facing west (-x) toward it; seen from the south, so the player's own
    # capsule, which stops the pick, does not hide it.
    stand = [SKIRMISHER[0] + 1.3, SKIRMISHER[1] + 0.5, SKIRMISHER[2]]
    driver.goto(stand, 8.0, azimuth=0.0)

    def at_spot():
        rows = driver.call(
            "world.query",
            {"data": {"components": [HEALTH_STATE, MOTION]}, "filter": {"with": [HEALTH_STATE]}},
        )
        return [
            row
            for row in rows
            if flat_distance(row["components"][MOTION]["position"], SKIRMISHER) < 1.0
        ]

    driver.wait(
        lambda: (len(at_spot()) == 1, lambda: f"{len(at_spot())} with health at the spot"),
        "the skirmisher, with health",
        WAIT,
    )
    skirmisher = at_spot()[0]["entity"]

    def health():
        return driver.call(
            "world.get_components", {"entity": skirmisher, "components": [HEALTH_STATE]}
        )["components"][HEALTH_STATE]["current"]

    assert health() == 40.0, f"health {health()}, not the default max"
    place(driver, stand)
    driver.expect("Actor", MOTION, {"grounded": True})
    motion = driver.get("Actor", MOTION)
    motion.update(facing=-math.pi / 2)
    driver.set("Actor", MOTION, motion)
    driver.mode("Play")
    driver.frames(5)
    assert target(driver) is None, f"targeting {target(driver)} before any click"
    expect_play_portraits(driver, 1)
    check_portrait_redrawn(driver)
    point_at(driver, skirmisher)
    driver.present("Nameplate/NameplateName")
    driver.absent("Nameplate/HealthBar")
    assert prompt(driver) == "[E] Target", f"prompt {prompt(driver)!r} before any click"
    check_tab(driver, skirmisher)
    click_actor(driver, skirmisher)
    assert target(driver) == skirmisher, f"targeting {target(driver)}, not the skirmisher"
    assert driver.get("TargetRingInner", VISIBILITY) == "Inherited", "no ring under the skirmisher"
    expect_play_portraits(driver, 2)
    driver.screenshot("target_portrait")
    shown = [
        driver.call("world.get_components", {"entity": gauge, "components": [VISIBILITY]})[
            "components"
        ][VISIBILITY]
        for gauge in driver.select("PlayPortrait/PortraitHealthGauge")
    ]
    assert shown == ["Inherited"] * 2, f"the portraits' gauges {shown}"
    # The player's gauge follows their health down, as the meter it reads does.
    player = driver.select("Actor")[0]
    driver.call(
        "world.insert_components",
        {"entity": player, "components": {HEALTH_STATE: {"current": 20.0}}},
    )
    driver.frames(5)
    level = driver.get("Actor", HEALTH_METER)["level"]
    assert abs(level - 0.4) < 1e-4, f"the player's meter at {level}, not 0.4"
    driver.screenshot("health_gauge")
    # On the skirmisher's layer, its realm's, which the camera draws.
    ring_layers = driver.get("TargetRingInner", RENDER_LAYERS)
    layers = driver.call(
        "world.get_components", {"entity": skirmisher, "components": [RENDER_LAYERS]}
    )["components"][RENDER_LAYERS]
    assert ring_layers == layers, f"the ring on layers {ring_layers}, the skirmisher on {layers}"
    assert health() == 40.0, "the click that targets attacked"
    driver.expect("ActionBar", VISIBILITY, "Inherited")
    driver.wait(
        lambda: (driver.get("BarSlot1", BAR_SLOT)["state"] == "Ready", "Strike not usable"),
        "Strike usable on the target",
        WAIT,
    )
    assert not in_combat(driver), "targeting started combat"
    # Before combat, Escape takes the bar away with the target.
    driver.key("Escape")
    driver.frames(2)
    assert target(driver) is None, f"targeting {target(driver)} after Escape"
    driver.expect("ActionBar", VISIBILITY, "Hidden")
    # E targets it as the click did, its first use of the two.
    assert prompt(driver) == "[E] Target", f"prompt {prompt(driver)!r} with no target"
    driver.key("KeyE")
    driver.frames(2)
    assert target(driver) == skirmisher, f"targeting {target(driver)} again, not the skirmisher"
    assert health() == 40.0, "the E that targets attacked"

    def wait_played_out():
        driver.wait(
            lambda: (driver.get_resource(COMBAT_CLOCK, at="action_left") <= 0.0, "still acting"),
            "the Strike to play out",
            {"seconds": 5},
        )
        driver.frames(3)

    for left, blow in [(30.0, "bar key"), (20.0, "bar click"), (10.0, "second click")]:
        wait_played_out()
        assert prompt(driver) == "[E] Attack", f"prompt {prompt(driver)!r} at {health()} health"
        if blow == "bar key":
            # From out of reach, the player walks to him first.
            place(driver, [stand[0], stand[1], stand[2] - 2.5])
            driver.expect("Actor", MOTION, {"grounded": True})
            driver.key("Digit1")
            driver.frames(2)
            assert driver.get("BarSlot1", BAR_SLOT)["queued"], "Strike not waiting on the walk"
            assert health() == 40.0, "struck from out of reach"
            driver.wait(
                lambda: (health() < 40.0, lambda: f"at {driver.get('Actor', MOTION)['position']}"),
                "the player to walk to the skirmisher and strike",
                {"seconds": 10},
            )
        elif blow == "bar click":
            driver.click("BarSlot1")
        else:
            click_actor(driver, skirmisher)
        driver.frames(5)
        assert health() == left, f"health {health()} after the {blow}, not {left}"
        assert driver.get("BarSlot1", BAR_SLOT)["pulse"] > 0, f"Strike not pulsing after the {blow}"
        driver.present("Nameplate/HealthBar")
        if blow == "bar key":
            assert in_combat(driver), "a blow did not start combat"
            # In combat, Escape lets go of the target, and the bar stays.
            driver.key("Escape")
            driver.frames(2)
            assert target(driver) is None, f"targeting {target(driver)} after Escape"
            assert driver.get("ActionBar", VISIBILITY) == "Inherited", "the bar went in combat"
            click_actor(driver, skirmisher)
            assert health() == left, "the click that targets again attacked"
        if blow == "bar click":
            # The pointer stays on Strike, risen and pulsing.
            driver.screenshot("action_bar")
            point_at(driver, skirmisher)
            driver.screenshot("health_bar")
    wait_played_out()
    # In combat E finds him though he is beside the player, who faces north, not only ahead.
    place(driver, stand)
    driver.expect("Actor", MOTION, {"grounded": True})
    motion = driver.get("Actor", MOTION)
    motion.update(facing=math.pi)
    driver.set("Actor", MOTION, motion)
    driver.frames(3)
    assert prompt(driver) == "[E] Attack", f"prompt {prompt(driver)!r} beside the skirmisher"
    driver.key("KeyE")
    driver.frames(5)
    assert health() == 0.0, f"health {health()} after the last blow"
    assert driver.get("BarSlot1", BAR_SLOT)["pulse"] > 0, "Strike not pulsing after E"
    assert prompt(driver) == "", f"prompt {prompt(driver)!r} on the dead"
    # The dead stays the target until his fall has been seen.
    assert target(driver) == skirmisher, f"targeting {target(driver)} as the skirmisher died"
    driver.wait(
        lambda: (target(driver) is None, lambda: f"still targeting {target(driver)}, dead"),
        "the dead skirmisher to be let go",
        {"seconds": 5},
    )
    driver.frames(2)
    assert driver.get("TargetRingInner", VISIBILITY) == "Hidden", "a ring with no target"
    expect_play_portraits(driver, 1)

    def dead():
        states = driver.call("world.query", {"data": {"components": [STATE]}})
        found = [row["components"][STATE] for row in states]
        return "Dead" in found, lambda: f"no actor dead: {found}"

    driver.wait(dead, "the skirmisher to die", {"seconds": 10})
    driver.screenshot("dead")
    driver.absent("Nameplate/HealthBar")
    # Its threat dies with it, which ends combat, and the bar goes; X peeks at it, nothing to strike.
    assert not in_combat(driver), "still in combat with the threat dead"
    driver.expect("ActionBar", VISIBILITY, "Hidden")
    driver.key("KeyX")
    driver.expect("ActionBar", VISIBILITY, "Inherited")
    for slot in ["BarSlot1", "BarSlot2", "BarSlot3"]:
        state = driver.get(slot, BAR_SLOT)["state"]
        assert state == "NoOccasion", f"{slot} {state} with no target and no foe"
    driver.seconds(0.5)
    driver.screenshot("action_bar_grayed")
    driver.key("KeyX")
    driver.expect("ActionBar", VISIBILITY, "Hidden")

    def set_health(current):
        driver.call(
            "world.insert_components",
            {"entity": skirmisher, "components": {HEALTH_STATE: {"current": current}}},
        )

    # Revived but wounded, so that there is a bar for leaving play to take away.
    set_health(10.0)
    driver.present("Nameplate/HealthBar")
    driver.mode("Edit")
    expect_play_portraits(driver, 0)
    driver.absent("Nameplate")


def check_tab(driver, nearest):
    """With no target, Tab targets the `nearest` combatant; then it goes clockwise round the player,
    as seen from above, through the kreekins to the south and back to him, and Shift-Tab goes the
    other way. Lets go of the target."""

    def turn(actor):
        """How far clockwise `actor` is from the nearest, round the player."""
        at = driver.call("world.get_components", {"entity": actor, "components": [MOTION]})
        x, _, z = at["components"][MOTION]["position"]
        stood = driver.get("Actor", MOTION)["position"]
        return math.atan2(z - stood[2], x - stood[0])

    def tab():
        driver.key("Tab")
        driver.frames(3)
        return target(driver)

    first = tab()
    assert first == nearest, f"Tab targeted {first}, not the nearest, {nearest}"
    found = [first]
    while (after := tab()) != nearest:
        assert after not in found, f"Tab came back to {after} before {nearest}: {found}"
        found.append(after)
    assert len(found) > 1, "Tab found no other combatant"
    turns = [(turn(actor) - turn(nearest)) % math.tau for actor in found]
    assert turns == sorted(turns), f"Tab did not go clockwise: {turns}"
    driver.press("ShiftLeft")
    back = tab()
    driver.release("ShiftLeft")
    assert back == found[-1], f"Shift-Tab went to {back}, not {found[-1]}, of {found}"
    driver.key("Escape")
    driver.frames(2)
    assert target(driver) is None, f"targeting {target(driver)} after Escape"


def expect_play_portraits(driver, n):
    """Waits until play shows `n` portraits (`PlayPortrait`), each drawn."""

    def check():
        found = driver.select("PlayPortrait")
        shown = [
            entity
            for entity in found
            if driver.call("world.get_components", {"entity": entity, "components": [VISIBILITY]})[
                "components"
            ][VISIBILITY]
            == "Inherited"
        ]
        return len(found) == len(shown) == n, lambda: f"{len(shown)} of {len(found)} shown"

    driver.wait(check, f"{n} portraits in play", WAIT)


def check_portrait_redrawn(driver):
    """The player's portrait, once drawn, has no copy of its actor left; a framing given to the
    player draws it again, from a new copy, which goes too."""

    def copies(n):
        found = driver.select("PortraitCopy")
        return len(found) == n, lambda: f"{len(found)} portrait copies"

    driver.wait(lambda: copies(0), "the drawn portrait's copy to go", WAIT)
    framing = {"aim": None, "distance": 3.0, "rise": None, "turn": None}
    driver.set("Actor", PORTRAIT_FRAMING, framing)
    driver.wait(lambda: copies(1), "the player's portrait to be drawn again", WAIT)
    driver.wait(lambda: copies(0), "the redrawn portrait's copy to go", WAIT)
    expect_play_portraits(driver, 1)


@stage("scenery")
def check_spears(driver):
    """The spear trap in the lair whose animation's `when` is `proximity(player, self, 3.0, 4.0)`
    (`proximate-spears`, at `SPEARS`, approached from +z): its spears stay up with the player 6 m
    off, go down with the player 2 m in front of it, and rise again once the player is back beyond
    4 m.
    Checked by eye in `spears_far.png`, `spears_near.png` and `spears_left.png`."""

    def stand(meters, name):
        at = [SPEARS[0], SPEARS[1] + 0.2, SPEARS[2] + meters]
        # Go To moves the view only while editing. Facing -z, so that the trap is the far wall,
        # not one the cutaway hides.
        driver.mode("Edit")
        driver.goto(at, 8.0, azimuth=math.pi)
        place(driver, at)
        driver.expect("Actor", MOTION, {"grounded": True})
        driver.mode("Play")
        # The spears' clip, `SpearsAction`, runs under a second.
        driver.seconds(1.5)
        print(f"{meters} m from the spears, actor {driver.get('Actor', MOTION)}")
        driver.screenshot(name)

    stand(6.0, "spears_far")
    stand(2.0, "spears_near")
    stand(6.0, "spears_left")
    driver.mode("Edit")


@stage("goals")
def check_guard_travels(driver):
    """The test guardsman's goals, his package's tree in `behaviors/playground.saga`, which
    `panoply.goal_trees` dumps with its source lines: while editing he holds still; in play he
    patrols his path (`Patrol`), from the end of the leg nearest where he stands, the second
    corner, by a route (`RouteTo`), poses at its end, and starts again from the first corner; back
    in editing he stands where he was placed, with no route or pose. The order of goals, and
    arrival, are checked by `cargo test`. Checked by eye in `guard.png`: he poses at the path's
    last corner."""
    guard = "Actor:playground.guard.test"

    def clip():
        play = component(driver, guard, PLAY_CLIP)
        return play and play["clip"]

    def position():
        return driver.get(guard, MOTION)["position"]

    def reach(index):
        """Past corner `index`: the path's last point is walked to; any other is rounded, inside
        it (D147), and passed once his route heads for the next."""
        corner = GUARD_CORNERS[index]
        last = index == len(GUARD_CORNERS) - 1
        after = GUARD_CORNERS[(index + 1) % len(GUARD_CORNERS)]

        def there():
            at = position()
            route = component(driver, guard, ROUTE_TO)
            if last:
                return flat_distance(at, corner) < 0.3, lambda: f"at {at}, route {route}"
            on = route is not None and flat_distance(route["goal"], after) < 0.1
            return on, lambda: f"at {at}, route {route}"

        driver.wait(there, f"the guardsman past corner {index}, {corner}", {"seconds": 15})

    def pose():
        driver.wait(lambda: (clip() is not None, "no pose"), "the guardsman to pose", {"seconds": 5})

    # South of his path, 3 m from where he stands, facing him (-z).
    at = [GUARD[0], GUARD[1] + 0.2, GUARD[2] + 3.0]
    driver.mode("Edit")
    driver.goto(at, 12.0, azimuth=math.pi)
    place(driver, at)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.present(f"{guard}/HumanoidArmature", timeout=WAIT)
    driver.wait(
        lambda: (component(driver, FIRST_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh under the guardsman",
        {"seconds": 30},
    )
    placed = position()
    assert flat_distance(placed, GUARD) < 0.1, f"the guardsman stands at {placed}, not {GUARD}"
    assert clip() is None, f"the guardsman poses ({clip()}) while editing"
    trees = driver.call("panoply.goal_trees", {"name": "playground.guard.test"}).get(guard, "")
    assert "behaviors::playground::Guardsman:" in trees, f"the guardsman's trees: {trees!r}"
    assert "@ behaviors/playground.saga:" in trees, f"no source lines in {trees!r}"

    driver.mode("Play")
    with driver.sped_up("the guardsman's patrol"):
        reach(1)
        reach(2)
        reach(3)
    pose()
    driver.seconds(1)
    state = driver.get(f"{guard}/HumanoidArmature", STATE)
    assert state == "Pose", f"the guardsman's skeleton is in {state}, not Pose"
    driver.screenshot("guard")
    with driver.sped_up("the guardsman's patrol again"):
        reach(0)
        reach(1)

    driver.mode("Edit")
    driver.frames(5)
    assert clip() is None, f"the guardsman still poses ({clip()}) after play"
    assert component(driver, guard, ROUTE_TO) is None, "the guardsman still has a route after play"
    driver.wait(
        lambda: (component(driver, guard, MOTION) is not None, "no motion"),
        "the guardsman's physics to start again",
        {"seconds": 5},
    )
    back = position()
    assert flat_distance(back, GUARD) < 0.1, f"the guardsman is at {back}, not put back at {GUARD}"


def spoken(driver, card="ConversationCard"):
    """The line `card` is given, the conversation's by default, or None. The dialogue format's
    smart punctuation curls apostrophes and joins ellipses, which are put back, to compare with the
    lines as the file has them."""
    line = driver.get(card, SPEECH_CARD, at="line")
    if isinstance(line, dict) and "Some" in line:
        line = line["Some"]
    return line["text"].replace("’", "'").replace("…", "...") if line else None


def wait_spoken(driver, text):
    driver.wait(
        lambda: (spoken(driver) == text, lambda: spoken(driver)),
        f"the card to speak {text!r}",
    )


def wait_enabled(driver, selector):
    """Waits until the option `selector` names has faded in and takes input."""
    driver.wait(
        lambda: (component(driver, selector, INTERACTION_DISABLED) is None, "disabled"),
        f"{selector} to take input",
    )


def prompt_shown(driver):
    """The prompt line as `prompt` gives it, or None while it is hidden."""
    if driver.get("InteractionPrompt", VISIBILITY) == "Hidden":
        return None
    return prompt(driver)


# The test guardsman's remarks and gripes, in `dialogue/playground.dialogue.md`.
GUARD_REMARKS = [
    "This is a peaceful town with nice, pleasant folks. I'd like to keep it that way.",
    "Talk to Ivy if you need a place to sleep.",
    "Have you come for the festival?",
    "New in town? You should probably talk to the Alcaldesa.",
    "More expeditioners on the road this morning. Grave robbers, the lot of them.",
    "They go poking in the old tombs, and it's us who'll pay for what they let out.",
]


TALKING_GUARD = "Actor:playground.guard.test"
BEFORE_YOU_GO = "Actually, before you go..."


def meet_guard(driver):
    """Starts play with the player on the test guardsman's first leg, toward the path's second
    corner, 2.5 m ahead of him and facing him: he walks into the interaction probe, a narrow box,
    and stays in it, where from beside his way he would cross it in a fraction of a second. Within
    3 m, his remarks' `proximity`."""
    leg = [GUARD_CORNERS[1][i] - GUARD[i] for i in (0, 2)]
    length = math.hypot(*leg)
    at = [GUARD[0] + 2.5 * leg[0] / length, GUARD[1] + 0.2, GUARD[2] + 2.5 * leg[1] / length]
    driver.mode("Edit")
    driver.goto(at, 12.0, azimuth=math.pi)
    place(driver, at)
    driver.expect("Actor", MOTION, {"grounded": True})
    motion = driver.get("Actor", MOTION)
    motion.update(facing=math.atan2(-leg[0], -leg[1]))
    driver.set("Actor", MOTION, motion)
    driver.mode("Play")


def ask_guard(driver):
    """Waits for the prompt to offer Talk, and opens the conversation with E."""
    driver.wait(
        lambda: (prompt(driver) == "[E] Talk", lambda: f"prompt {prompt(driver)!r}"),
        "the prompt to offer Talk, facing the guardsman",
    )
    driver.key("KeyE")
    driver.present("Conversation")


def choose_option(driver, option, text):
    """Clicks the option numbered `option` once its caption is `text`, its apostrophes
    straightened, and it takes input. The options before it may still be there at first."""

    def caption():
        found = driver.select(f"Option{option}/Caption")
        if not found:
            return None
        texts = driver.call(
            "world.get_components", {"entity": found[0], "components": [TEXT], "strict": False}
        )["components"]
        return texts[TEXT].replace("’", "'") if TEXT in texts else None

    driver.wait(
        lambda: (caption() == text, caption), f"option {option} to be {text!r}", {"seconds": 10}
    )
    wait_enabled(driver, f"Option{option}")
    driver.click(f"Option{option}")


@stage("dialogue", SMOKE)
def check_guard_talks(driver):
    """Standing on the test guardsman's first leg, facing him as he walks toward the player when
    play starts, he makes a remark on the remark card, one of his own package's or of his
    exemplar's gripes, and the prompt offers Talk. E asks him: the remark goes, the conversation
    holding the floor, he stops his patrol and the conversation opens on his greeting and
    `@start`'s options with the way out last. Space, once they have faded in, chooses nothing. A
    click on the first option goes to `bumbee`: its two lines are spoken in turn, the first
    leaving as its reading time runs out, the options only with the second. `bumbee`'s first
    option goes back to `@start` on four lines: on the first, the prompt line is empty until
    Escape, a guess at the skip key, shows "[Space] Continue" without skipping or leaving; then
    Space, a click on the card and Space skip, and at the last line the prompt goes. Opening, the
    conversation targets him. With the options shown, Escape takes the way out, which the lunch
    quest, not begun, has taken over: he speaks again. Escape then leaves: the screen closes, he is
    no longer asked nor the target, and he walks on.
    The controller's rules are checked by `cargo test`. Checked by eye in `conversation.png`: at
    the bottom of the view, his greeting on the speech card, "Guardsman:" before it, and right of
    it four options, each a green icon, a question mark but on Goodbye's exclamation mark, and
    its caption. In `conversation_line.png`, "[Space] Continue" below the card."""
    guard = TALKING_GUARD
    meet_guard(driver)

    def remark():
        return spoken(driver, "RemarkCard")

    driver.wait(lambda: (remark() in GUARD_REMARKS, remark), "the guardsman's remark")
    ask_guard(driver)
    # The conversation takes the floor, cutting the remark off.
    assert remark() is None, f"remark {remark()!r} in the conversation"
    driver.expect(guard, TALK, {"asked": True})
    speaker = driver.select(guard)[0]
    assert target(driver) == speaker, f"targeting {target(driver)}, not the guardsman"
    driver.seconds(OPENED)
    for index in range(4):
        driver.present(f"Option{index}")
    driver.absent("Option4")
    wait_enabled(driver, "Option0")
    # Space skips lines, and never chooses an option.
    driver.key("Space")
    driver.frames(3)
    driver.present("Option0", {"frames": 0})
    driver.screenshot("conversation")
    driver.click("Option0")
    driver.absent("Option0")
    wait_spoken(driver, "Indeed! The annual bumbee grower's faire is nearly upon us.")
    # Its reading time, about 3 s, runs out.
    driver.present("Option1", {"seconds": 6})
    driver.absent("Option2")
    assert spoken(driver) == "It's the high point of the year around here.", spoken(driver)
    wait_enabled(driver, "Option0")
    driver.click("Option0")
    driver.absent("Option0")
    first = "You've never heard of bumbees? You must really not be from around here."
    wait_spoken(driver, first)
    # Nothing prompts the skip until a key the player might take for it: Escape shows the skip key
    # on the prompt line, and neither skips the line nor leaves.
    assert prompt_shown(driver) is None, f"prompt {prompt_shown(driver)!r} before a guess"
    driver.key("Escape")
    driver.wait(
        lambda: (prompt_shown(driver) == "[Space] Continue", lambda: prompt_shown(driver)),
        "the skip key's prompt",
    )
    assert spoken(driver) == first, f"Escape skipped to {spoken(driver)!r}"
    driver.present("Conversation", {"frames": 0})
    # The card shows the line in full, past the old line's fade and the pause.
    driver.expect("ConversationCard", SPEECH_CARD, {"alpha": 1.0})
    driver.screenshot("conversation_line")
    driver.key("Space")
    wait_spoken(driver, "Anyway, a bumbee is a kind of vegetable that grows around here.")
    driver.click("ConversationCard")
    wait_spoken(
        driver,
        "You can do all kinds of things with them. Make bumbee stew, bumbee pie, bumbee wine, "
        "even bumbee candy!",
    )
    driver.key("Space")
    wait_spoken(driver, "Anyway, you'll find out about it soon enough.")
    driver.wait(
        lambda: (prompt_shown(driver) is None, lambda: prompt_shown(driver)),
        "the prompt to go at the last line",
    )
    driver.present("Option3")
    wait_enabled(driver, "Option3")
    driver.key("Escape")
    wait_spoken(driver, BEFORE_YOU_GO)
    driver.absent("Option2")
    driver.present("Option1")
    wait_enabled(driver, "Option1")
    driver.key("Escape")
    driver.absent("Conversation")
    driver.expect(guard, TALK, {"asked": False})
    assert target(driver) is None, f"still targeting {target(driver)} after the conversation"
    driver.absent("SystemMenu")
    driver.wait(
        lambda: (component(driver, guard, ROUTE_TO) is not None, "no route"),
        "the guardsman to walk on",
        {"seconds": 5},
    )
    driver.mode("Edit")


@stage("dialogue", "interaction")
def check_free_lunch(driver):
    """The quest "A Free Lunch", from its offer to its end. Goodbye brings "Actually, before you
    go...", and the lunch is agreed to. The player takes it from its sarcophagus
    (`open_lunch_chest`), after which the guardsman is offered it: chosen, it leaves the player's
    inventory, he thanks them, and the conversation ends. Talked to again, he offers neither, and
    Goodbye is the screen's own, which leaves at once. The character menu's Quests tab, on L, shows
    the quest's hint once it is agreed to (`quests_tab.png`), and that it is completed at its end."""
    meet_guard(driver)
    ask_guard(driver)
    choose_option(driver, 3, "Goodbye.")
    wait_spoken(driver, BEFORE_YOU_GO)
    choose_option(driver, 0, "What is it?")
    # The reply is one long line, whose options show only once it has faded in.
    choose_option(driver, 0, "All right, I'll fetch the lunch.")
    driver.absent("Conversation")
    hint = "The guardsman has asked you to retrieve his lunch."
    expect_quest(driver, "A Free Lunch", "Active", hint, screenshot="quests_tab")
    driver.mode("Edit")

    open_lunch_chest(driver)

    carried = len(component(driver, "Actor", CONTENTS))
    meet_guard(driver)
    ask_guard(driver)
    driver.present("Option4")
    choose_option(driver, 0, "Here's the lunch you asked for.")
    wait_spoken(driver, "Thanks, you're a life-saver!")
    held = len(component(driver, "Actor", CONTENTS))
    assert held == carried - 1, f"the player holds {held} entries, not one fewer than {carried}"
    driver.absent("Conversation", {"seconds": 10})
    driver.mode("Edit")

    meet_guard(driver)
    ask_guard(driver)
    driver.present("Option3")
    driver.absent("Option4")
    choose_option(driver, 3, "Goodbye.")
    driver.absent("Conversation")
    hint = "You brought lunch to the hungry guardsman."
    expect_quest(driver, "A Free Lunch", "Completed", hint)
    driver.mode("Edit")


def expect_quest(driver, title, status, hint, screenshot=None):
    """Opens the Quests tab with L, clicks the quest's row, checks what the detail shows of it, and
    closes the menu with L."""
    driver.key("KeyL")
    driver.present("CharacterMenu")
    driver.seconds(OPENED)
    driver.click(f"CharacterMenu/QuestList/{title}")
    driver.expect("CharacterMenu/QuestTitle", TEXT, title)
    driver.expect("CharacterMenu/QuestStatus", TEXT, status)
    driver.expect("CharacterMenu/QuestHint", TEXT, hint)
    if screenshot:
        driver.screenshot(screenshot)
    driver.key("KeyL")
    driver.absent("CharacterMenu")


def door_open(driver, door):
    return driver.call("world.get_components", {"entity": door, "components": [DOOR_STATE]})[
        "components"
    ][DOOR_STATE]["open"]


@stage("goals", "navigation")
def check_lab_path(driver):
    """The goal lab's path actor, its package `PathWalker` in `behaviors/playground.saga`: in play
    it patrols `lab.path.square`, its route to the path leaving its pen by the shut door, which it
    stops at, opens (`DoorWork`), goes through and shuts behind it. It rounds the path's corners
    without stopping, and at its last point, by the sign, turns to face the sign (`LookAt`) and
    stands there with no route or pose (`Wait`), woken by its wake rather than an action's end,
    then goes round again. The player dropped beside its path within 2 m of it, a `when`'s
    `proximity`, it stops and faces the player (`FaceToward`), a higher tree pre-empting its
    patrol; once the player has gone, it walks on to the end of the leg it was on. Its goals'
    order, the wake, pre-emption, the door's stops and the work at them are checked by
    `cargo test`. Checked by eye in `lab_door.png`: the actor at the door, reaching, the leaf
    swinging open; in `lab_path.png`: the actor at the square's corner, facing the signpost; in
    `lab_patrol.png`: the actor beginning to round a corner, on an arc inside it; and in
    `lab_face.png`: the actor stopped on its leg, facing the player."""

    driver.mode("Edit")
    driver.goto(LAB_CORNER, 16.0, azimuth=math.pi)
    place(driver, LAB_PLAYER)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.present(LAB_ACTOR, timeout=WAIT)
    driver.wait(
        lambda: (component(driver, LAB_ACTOR, MOTION) is not None, "no motion"),
        "the lab's path actor",
        WAIT,
    )
    placed = component(driver, LAB_ACTOR, MOTION)["position"]
    assert flat_distance(placed, LAB_PATH_ACTOR) < 0.1, f"the path actor stands at {placed}"
    driver.wait(
        lambda: (component(driver, LAB_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh under the lab",
        {"seconds": 30},
    )

    def motion():
        return component(driver, LAB_ACTOR, MOTION)

    def at_corner():
        at = motion()["position"]
        return flat_distance(at, LAB_CORNER) < 0.3, lambda: f"at {at}"

    def facing_sign():
        now = motion()
        sign = math.atan2(LAB_SIGN[0] - now["position"][0], LAB_SIGN[2] - now["position"][2])
        off = angle_between(now["facing"], sign)
        return abs(off) < FACING_DISTANCE, lambda: f"{off:.3f} rad off the sign"

    rows = driver.call(
        "world.query",
        {
            "data": {"components": [DOOR_STATE, GLOBAL_TRANSFORM]},
            "filter": {"with": [DOOR_STATE]},
        },
    )
    door = min(
        rows, key=lambda row: flat_distance(row["components"][GLOBAL_TRANSFORM][9:], LAB_DOOR)
    )["entity"]
    assert not door_open(driver, door), "the pen's door starts open"

    def opening():
        work = component(driver, LAB_ACTOR, DOOR_WORK)
        return work is not None and work["opened"] is not None, lambda: f"door work {work}"

    driver.mode("Play")
    with driver.sped_up("the path actor to the door"):
        driver.wait(opening, "the path actor to open the pen's door", {"seconds": 30})
    at = motion()["position"]
    assert flat_distance(at, LAB_DOOR) < 1.5, f"opened the door from {at}"
    assert door_open(driver, door), "the door is not open"
    driver.seconds(1.0)
    driver.screenshot("lab_door")

    def through_and_shut():
        at = motion()["position"]
        shut = not door_open(driver, door)
        return at[0] < LAB_DOOR[0] and shut, lambda: f"at {at}, door shut {shut}"

    with driver.sped_up("the path actor to the sign"):
        driver.wait(
            through_and_shut, "the path actor through the door, shut behind", {"seconds": 15}
        )
        driver.wait(at_corner, "the path actor at the corner by the sign", {"seconds": 90})
    driver.wait(facing_sign, "the path actor to face the sign", {"seconds": 5})
    driver.seconds(2)
    for type_path in (ROUTE_TO, PLAY_CLIP, TURN_TO):
        found = component(driver, LAB_ACTOR, type_path)
        assert found is None, f"the path actor has {type_path} while it waits: {found}"
    ok, why = at_corner()
    assert ok, f"the path actor left the corner while it waits, {why()}"
    driver.screenshot("lab_path")
    driver.wait(
        lambda: (not at_corner()[0], "still at the corner"),
        "the path actor to walk on",
        {"seconds": 5},
    )

    # Round the square's next corner, the path's second point, never stopping to turn.
    speeds = []

    def round_corner():
        at = motion()["position"]
        near = flat_distance(at, LAB_SECOND) < 1.2
        if near:
            if not speeds:
                driver.screenshot("lab_patrol")
            speeds.append(component(driver, LAB_ACTOR, INTENT)["speed"])
        return bool(speeds) and not near, lambda: f"at {at}, {len(speeds)} samples"

    driver.wait(round_corner, "the path actor round the square's corner", {"seconds": 30})
    assert min(speeds) > 0, f"the path actor stopped at the corner: speeds {speeds}"

    # The player dropped ahead of it on its leg, beside the path: it stops within 2 m and faces
    # the player, its patrol pre-empted.
    on_leg = motion()["position"]
    player_at = [on_leg[0] + 2.5, 0.2, LAB_SECOND[2] + 1.2]
    place(driver, player_at)

    def facing_player():
        now = motion()
        player = driver.get("Actor", MOTION)["position"]
        toward = math.atan2(player[0] - now["position"][0], player[2] - now["position"][2])
        off = angle_between(now["facing"], toward)
        route = component(driver, LAB_ACTOR, ROUTE_TO)
        return route is None and abs(off) < 0.35, lambda: f"{off:.3f} rad off, route {route}"

    driver.wait(facing_player, "the path actor to stop and face the player", {"seconds": 10})
    stopped = motion()["position"]
    assert flat_distance(stopped, player_at) < 2.1, f"stopped at {stopped}, far from the player"
    driver.screenshot("lab_face")

    # The player gone, it walks on to the end of its leg, not back to the path's start.
    place(driver, LAB_PLAYER)

    def walks_on():
        route = component(driver, LAB_ACTOR, ROUTE_TO)
        goal = route and route["goal"]
        return bool(goal) and flat_distance(goal, LAB_THIRD) < 0.1, lambda: f"route {route}"

    driver.wait(walks_on, "the path actor to walk on along its leg", {"seconds": 10})
    # A second lap, to the sign again.
    with driver.sped_up("the path actor round the square"):
        driver.wait(at_corner, "the path actor at the corner by the sign again", {"seconds": 60})
    driver.wait(facing_sign, "the path actor to face the sign again", {"seconds": 5})
    driver.mode("Edit")


@stage("goals", SMOKE)
def check_lab_wander(driver):
    """The goal lab's wander actor, its tree in `panoply_goals`: in play it walks to a random spot
    in `lab.wander.region` and stands there, again and again, each spot in the region and none in
    its fenced corner, which no route reaches. At the first spot it takes up a broom in its left
    hand (`Equip`), which it carries as it walks on, and puts away on leaving play. Sampling, the
    mesh under a spot, the tries after a failed route, and when an `Equip` takes its item up are
    checked by `cargo test`. Checked by eye in `lab_wander.png`: the actor standing at a spot among
    the obstacles, broom in hand."""

    driver.mode("Edit")
    driver.goto(LAB_REGION, 24.0, azimuth=math.pi)
    place(driver, LAB_WANDER_PLAYER)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.present(LAB_WANDERER, timeout=WAIT)
    driver.wait(
        lambda: (component(driver, LAB_WANDERER, MOTION) is not None, "no motion"),
        "the lab's wander actor",
        WAIT,
    )
    driver.wait(
        lambda: (component(driver, LAB_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh under the lab",
        {"seconds": 30},
    )

    def in_region(at):
        return all(abs(at[i] - LAB_REGION[i]) <= LAB_REGION_HALF + 0.3 for i in (0, 2))

    def in_fenced(at):
        (x0, z0), (x1, z1) = LAB_FENCED
        return x0 < at[0] < x1 and z0 < at[2] < z1

    # The goal of each route it stands at the end of. A route to the fenced corner gives up at once,
    # which leaves it without a route where it was: not a spot.
    spots = []
    goal = [None]

    def three_spots():
        at = component(driver, LAB_WANDERER, MOTION)["position"]
        assert not in_fenced(at), f"the wander actor is in the fenced corner, at {at}"
        route = component(driver, LAB_WANDERER, ROUTE_TO)
        if route is not None:
            goal[0] = route["goal"]
        elif goal[0] is not None:
            ended, goal[0] = goal[0], None
            assert in_region(at), f"the wander actor stopped outside its region, at {at}"
            if flat_distance(at, ended) < 0.6:
                spots.append(ended)
            else:
                print(f"the wander actor gave up its route to {ended}, at {at}")
        return len(spots) >= 3, lambda: f"at {at}, spots {spots}"

    broom = f"{LAB_WANDERER}/weapon.L/WieldedModel"
    driver.mode("Play")
    with driver.sped_up("the wander actor's three spots"):
        driver.wait(three_spots, "the wander actor to stand at three spots", {"seconds": 90})
    # Only that they differ: random spots may be close.
    apart = min(flat_distance(a, b) for a, b in zip(spots, spots[1:]))
    assert apart > 0.001, f"the wander actor stood at one spot twice running: {spots}"
    # It stands for 2 s at a spot, holding the broom.
    driver.present(broom, timeout={"seconds": 1.5})
    driver.screenshot("lab_wander")
    driver.wait(
        lambda: (component(driver, LAB_WANDERER, ROUTE_TO) is not None, "standing"),
        "the wander actor to walk on",
        WAIT,
    )
    driver.present(broom, timeout={"frames": 0})
    driver.mode("Edit")
    driver.absent(broom)


@stage("goals")
def check_lab_fixture(driver):
    """The goal lab's fixture stage, its trees in `panoply_goals`: in play the smith travels to
    the nearer of `lab.fixture.anvil`'s `use` marks, faces the anvil and works it (`Anvil`), hammer
    and tongs in hand, and the player walking into it while it works does not move it. The cook, sent to
    `lab.fixture.cookpot`'s `work` mark from nearer than the pot's collider lets anyone stand, fails and
    stands where it was placed. The worker chops at `lab.fixture.worktable` (`Chop`): it stands on a `use` mark,
    knife in hand, facing the nearest `work` mark, and its clip's knock is heard. Choosing a mark by route length,
    standing closely, the slack and the waits are checked by `cargo test`. Checked by eye in
    `lab_fixture.png`: the smith at the anvil's west side, facing it, hammering red-hot steel held
    in the tongs, and the cook idle
    west of the pot."""

    driver.mode("Edit")
    driver.goto(LAB_ANVIL, 14.0, azimuth=math.pi)
    place(driver, LAB_FIXTURE_PLAYER)
    driver.expect("Actor", MOTION, {"grounded": True})
    for actor in (LAB_SMITH, LAB_COOK, LAB_WORKER):
        driver.present(actor, timeout=WAIT)
        driver.wait(
            lambda actor=actor: (component(driver, actor, MOTION) is not None, "no motion"),
            f"{actor}'s motion",
            WAIT,
        )
    driver.wait(
        lambda: (component(driver, LAB_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh under the lab",
        {"seconds": 30},
    )

    def smith_at_work():
        play = component(driver, LAB_SMITH, PLAY_CLIP)
        at = component(driver, LAB_SMITH, MOTION)["position"]
        return bool(play) and play["clip"] == "WorkAnvil", lambda: f"at {at}, playing {play}"

    driver.mode("Play")
    with driver.sped_up("the smith to the anvil"):
        driver.wait(smith_at_work, "the smith to work at the anvil", {"seconds": 30})
    # Two tools at once, one in each hand: the later Equip does not put the earlier away.
    for tool in ("weapon.R/WieldedModel/SmithingHammer", "weapon.L/WieldedModel/SmithingTongs"):
        driver.present(f"{LAB_SMITH}/{tool}", timeout={"seconds": 2})
    smith = component(driver, LAB_SMITH, MOTION)
    at = smith["position"]
    print(
        f"the smith works {flat_distance(at, LAB_ANVIL_WEST):.3f} m from the west mark, "
        f"{flat_distance(at, LAB_ANVIL):.3f} m from the anvil"
    )
    assert flat_distance(at, LAB_ANVIL_WEST) < 0.2, f"the smith works at {at}"
    anvil = math.atan2(LAB_ANVIL[0] - at[0], LAB_ANVIL[2] - at[2])
    off = angle_between(smith["facing"], anvil)
    assert abs(off) < FACING_DISTANCE, f"the smith works {off:.3f} rad off the anvil"

    # Walked into while it works, it stands its ground.
    driver.set("Actor", TRAVEL, {"waypoints": [at], "speed": WALK})

    def pressing():
        player = driver.get("Actor", MOTION)["position"]
        return flat_distance(player, at) < 0.8, lambda: f"the player at {player}"

    driver.wait(pressing, "the player to walk into the smith", {"seconds": 10})
    driver.seconds(1.0)
    # Read before the screenshot, whose saving can outlast the pose's hold.
    pushed = component(driver, LAB_SMITH, MOTION)["position"]
    still_working = component(driver, LAB_SMITH, PLAY_CLIP) is not None
    driver.screenshot("lab_fixture")
    driver.call(
        "world.remove_components", {"entity": driver.select("Actor")[0], "components": [TRAVEL]}
    )
    assert still_working, "the smith's pose ended before the push was checked"
    assert flat_distance(pushed, at) < 0.05, f"the smith was pushed from {at} to {pushed}"

    for type_path in (ROUTE_TO, PLAY_CLIP):
        found = component(driver, LAB_COOK, type_path)
        assert found is None, f"the cook has {type_path}, out of reach of its mark: {found}"
    cook = component(driver, LAB_COOK, MOTION)["position"]
    assert flat_distance(cook, LAB_COOK_PLACED) < 0.1, f"the cook moved to {cook}"

    def chopping():
        play = component(driver, LAB_WORKER, PLAY_CLIP)
        at = component(driver, LAB_WORKER, MOTION)["position"]
        return bool(play) and play["clip"] == "KitchenWork", lambda: f"at {at}, playing {play}"

    with driver.sped_up("the worker to the worktable"):
        driver.wait(chopping, "the worker to chop at the worktable", {"seconds": 30})
    # The clip knocks on every loop, each knock an entity while it is heard.
    driver.present("KitchenWorkSound", timeout={"seconds": 3})
    # The knife's model spawns once its file loads, which on its first use can be a few frames
    # after the clip starts: within the clip's hold.
    driver.present(f"{LAB_WORKER}/weapon.R/WieldedModel", timeout={"seconds": 2})
    worker = component(driver, LAB_WORKER, MOTION)
    at = worker["position"]
    stand = min(LAB_WORKTABLE_USE, key=lambda mark: flat_distance(at, mark))
    board = min(LAB_WORKTABLE_WORK, key=lambda mark: flat_distance(at, mark))
    print(
        f"the worker chops {flat_distance(at, stand):.3f} m from the use mark at {stand}, "
        f"{flat_distance(at, LAB_WORKTABLE):.3f} m from the table"
    )
    assert flat_distance(at, stand) < 0.2, f"the worker chops at {at}"
    facing = math.atan2(board[0] - at[0], board[2] - at[2])
    off = angle_between(worker["facing"], facing)
    assert abs(off) < FACING_DISTANCE, f"the worker chops {off:.3f} rad off its board"
    driver.mode("Edit")


@stage("goals")
def check_lab_arena(driver):
    """The goal lab's arena actor, its package `Approacher` in `behaviors/playground.saga`: in play
    it comes up to the player, and as the player trots off round a pillar follows on one route after
    another, never standing half a second between them (`Approach`). Once the player stops, it stands in range,
    facing them, and once the player has gone, goes home. When it routes again, its pace, and what
    fails it are checked by `cargo test`. Checked by eye in `lab_arena.png`: the actor standing by
    the player, facing them, beyond the pillars from the waymark."""

    driver.mode("Edit")
    driver.goto(LAB_ARENA, 20.0, azimuth=math.pi)
    place(driver, LAB_ARENA_PLAYER)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.present(LAB_ARENA_ACTOR, timeout=WAIT)
    driver.wait(
        lambda: (component(driver, LAB_ARENA_ACTOR, MOTION) is not None, "no motion"),
        "the lab's arena actor",
        WAIT,
    )
    driver.wait(
        lambda: (component(driver, LAB_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh under the lab",
        {"seconds": 30},
    )

    def with_player():
        now = component(driver, LAB_ARENA_ACTOR, MOTION)
        player = driver.get("Actor", MOTION)["position"]
        at = now["position"]
        distance = flat_distance(at, player)
        off = angle_between(now["facing"], math.atan2(player[0] - at[0], player[2] - at[2]))
        route = component(driver, LAB_ARENA_ACTOR, ROUTE_TO)
        ok = route is None and distance <= APPROACH_RANGE and abs(off) < 0.35
        return ok, lambda: f"{distance:.2f} m and {off:.3f} rad off, route {route}"

    driver.mode("Play")
    driver.wait(with_player, "the arena actor to come up to the player", {"seconds": 10})

    goals = []
    track = []
    stood = component(driver, LAB_ARENA_ACTOR, MOTION)["position"]

    def followed():
        route = component(driver, LAB_ARENA_ACTOR, ROUTE_TO)
        if route is not None and route["goal"] not in goals:
            goals.append(route["goal"])
        at = component(driver, LAB_ARENA_ACTOR, MOTION)["position"]
        player = driver.get("Actor", MOTION)["position"]
        walking = component(driver, "Actor", TRAVEL) is not None
        # From when it sets off until the player stops.
        if walking and (track or flat_distance(at, stood) > 0.05):
            track.append((player, at))
        return not walking, lambda: f"routes to {goals}"

    driver.set("Actor", TRAVEL, {"waypoints": LAB_ARENA_WALK, "speed": TROT})
    driver.wait(followed, "the player to go round the pillar", {"seconds": 20})
    waited = longest_wait(track)
    print(
        f"the arena actor took {len(goals)} routes, {len(track)} samples; the player went at most "
        f"{waited:.2f} m while it stood"
    )
    assert len(goals) >= 3, f"the arena actor took only {len(goals)} routes: {goals}"
    assert len(track) >= 20, f"only {len(track)} samples of the arena actor on its way"
    # Half a second at the player's trot.
    assert waited < TROT / 2, f"the arena actor stood while the player went {waited:.2f} m"
    driver.wait(with_player, "the arena actor to catch up with the player", {"seconds": 10})
    driver.screenshot("lab_arena")

    place(driver, LAB_WANDER_PLAYER)

    def home():
        at = component(driver, LAB_ARENA_ACTOR, MOTION)["position"]
        route = component(driver, LAB_ARENA_ACTOR, ROUTE_TO)
        near = flat_distance(at, LAB_ARENA_HOME) < 1.3
        return near and route is None, lambda: f"at {at}, route {route}"

    with driver.sped_up("the arena actor home"):
        driver.wait(home, "the arena actor to go home", {"seconds": 30})
    driver.mode("Edit")


@stage("goals")
def check_lab_park(driver):
    """The goal lab's parking actor, its package `Parker` in `behaviors/playground.saga`: in play it
    sits exactly on the chair's mark, though the table is in its way, then lies in the double bed.
    With the player at the `enter` mark nearest it, it gets out at the other. The steps in and out,
    and what gets it up, are checked by `cargo test`."""
    driver.mode("Edit")
    driver.goto(LAB_PARK, 14.0)
    place(driver, LAB_PARK_PLAYER)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.present(LAB_PARKER, timeout=WAIT)
    driver.wait(
        lambda: (component(driver, LAB_PARKER, MOTION) is not None, "no motion"),
        "the lab's parking actor",
        WAIT,
    )
    driver.wait(
        lambda: (component(driver, LAB_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh under the lab",
        {"seconds": 30},
    )

    def parked(pose):
        def check():
            parking = component(driver, LAB_PARKER, PARKING)
            ok = parking is not None and parking["pose"] == pose and parking["step"] == "Parked"
            return ok, lambda: f"parking {parking}"

        return check

    driver.mode("Play")
    driver.wait(parked("Sit"), "the parking actor to sit down", {"seconds": 20})
    sat = component(driver, LAB_PARKER, MOTION)["position"]
    assert flat_distance(sat, LAB_CHAIR_SEAT) < 0.02, f"sat at {sat}, not on the chair"
    state = component(driver, f"{LAB_PARKER}/HumanoidArmature", STATE)
    assert state == "Parked", f"playing {state} in the chair"

    driver.wait(parked("Sleep"), "the parking actor to lie down", {"seconds": 30})
    lying = component(driver, LAB_PARKER, MOTION)["position"]
    near, far = sorted(
        component(driver, LAB_PARKER, PARKING)["exits"], key=lambda at: flat_distance(at, lying)
    )
    place(driver, [near[0], near[1] + 0.2, near[2]])
    driver.screenshot("lab_park")
    exits = []

    def out():
        parking = component(driver, LAB_PARKER, PARKING)
        if parking is not None and parking["exit"] is not None:
            exits.append(parking["exit"])
        return parking is None, lambda: f"parking {parking}"

    driver.wait(out, "the parking actor to get up", {"seconds": 15})
    print(f"got out at {exits[-1:]}, the player at {near}")
    assert exits, "never saw where it got out"
    assert flat_distance(exits[-1], far) < 0.02, f"got out at {exits[-1]}, not at {far}"
    driver.mode("Edit")


# After the lab's stages: in play there, the path actor opens its pen's door, which stays open.
@stage("interaction")
def check_sign(driver):
    """The goal lab's signpost, whose `Readable` requires `Writing`, holds a phrase of two lines,
    its instance's override. Facing its post, the prompt offers Read, and E opens the reader, which
    hides the prompt, and Escape closes it, and Read is offered again. A click on it from out of
    reach walks the player up to it, though it has no use marks, and opens the reader."""
    # The lab's precinct, (0, 3), loads once the camera is there.
    driver.goto(LAB_SIGN, 8.0)

    def signs():
        rows = driver.call(
            "world.query",
            {
                "data": {"components": [WRITING, GLOBAL_TRANSFORM]},
                "filter": {"with": [WRITING]},
            },
        )
        near = [
            row
            for row in rows
            if flat_distance(row["components"][GLOBAL_TRANSFORM][9:], LAB_SIGN) < 1.0
        ]
        return bool(near), f"{len(rows)} writings, none at the lab's sign"

    driver.wait(signs, "the lab's sign to load", WAIT)
    row = min(
        driver.call(
            "world.query",
            {
                "data": {"components": [WRITING, GLOBAL_TRANSFORM]},
                "filter": {"with": [WRITING]},
            },
        ),
        key=lambda row: flat_distance(row["components"][GLOBAL_TRANSFORM][9:], LAB_SIGN),
    )
    text = row["components"][WRITING]["text"]
    assert "\n" in text, f"the lab's sign reads {text!r}, not two lines"
    # An affine: three axes, then the translation. The post is `WoodenSignPost`'s collider.
    affine = row["components"][GLOBAL_TRANSFORM]
    post = [
        affine[9 + i] + affine[i] * SIGN_POST[0] + affine[3 + i] * SIGN_POST[1]
        + affine[6 + i] * SIGN_POST[2]
        for i in range(3)
    ]
    # West of it, facing east (+x).
    stand = [post[0] - 1.0, post[1] + 0.2, post[2]]
    driver.goto(stand, 8.0)
    place(driver, stand)
    driver.expect("Actor", MOTION, {"grounded": True})
    motion = driver.get("Actor", MOTION)
    motion.update(facing=math.pi / 2)
    driver.set("Actor", MOTION, motion)
    driver.mode("Play")
    driver.frames(5)
    print(f"sign post at {post}, actor {driver.get('Actor', MOTION)}, text {text!r}")
    assert prompt(driver) == "[E] Read", f"prompt {prompt(driver)!r} at the sign"
    driver.key("KeyE")
    driver.present("Reader")
    driver.seconds(OPENED)
    driver.screenshot("sign_read")
    shown = driver.get("InteractionPrompt", VISIBILITY)
    assert shown == "Hidden", f"the prompt is {shown!r} over the reader"
    driver.key("Escape")
    driver.absent("Reader")
    driver.seconds(0.5)
    assert prompt(driver) == "[E] Read", f"prompt {prompt(driver)!r} after reading"

    # Out of reach (1.5 m), and short of the patrol's fence, whose corner is 3.1 m from the post.
    stand_facing(driver, [stand[0] - 1.0, *stand[1:]], math.pi / 2)
    click_scenery(driver, row)
    driver.present("Reader", timeout={"seconds": 5})
    driver.seconds(OPENED)
    driver.key("Escape")
    driver.absent("Reader")
    driver.mode("Edit")


@stage("navigation")
def check_route(driver):
    """In play, at `SPOT`, a click on the ground below the player in the view gives the player a
    route there (`PlannedRoute`), from where it stands, which it walks to its end (R92). With
    Navigation shown, checked by eye in `route.png`: a yellow line from the player to the point
    clicked, ending in an arrowhead, lying on the mesh."""
    driver.goto(SPOT, 20.0)
    place(driver, SPOT)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.wait(
        lambda: (component(driver, FIRST_PRECINCT, NAV_MESH) is not None, "no mesh"),
        "the navigation mesh under the player",
        {"seconds": 30},
    )
    driver.mode("Play")
    driver.set_resource(DEBUG_VIEWS, True, at="navigation")
    # Held where it stands until the route is seen, which would otherwise end with the walk.
    driver.set("Actor", HELD, {})
    window, scale, middle, _ = view_points(driver)
    move_pointer(driver, window, scale, (middle[0] + 60, middle[1] + 150))
    button(driver, window, "Pressed")
    button(driver, window, "Released")
    driver.wait(
        lambda: (component(driver, "Actor", PLANNED_ROUTE) is not None, "no route"),
        "the player's route",
        {"seconds": 2},
    )
    route = component(driver, "Actor", PLANNED_ROUTE)
    waypoints, reached = route["waypoints"], route["reached"]
    print(f"route: {len(waypoints)} points, reached {reached}, from {waypoints[0]} to {waypoints[-1]}")
    assert reached, f"the click's point was not reached: {route}"
    assert len(waypoints) >= 2, f"a route of {len(waypoints)} points"
    start = driver.get("Actor", MOTION)["position"]
    assert flat_distance(waypoints[0], start) < 1.0, f"starts at {waypoints[0]}, not {start}"
    driver.present("NavRouteView/NavRouteLine")
    driver.frames(3)
    driver.screenshot("route")
    driver.set_resource(DEBUG_VIEWS, False, at="navigation")

    # Let go, it walks there, and the route goes with the walk's end.
    entity = driver.select("Actor")[0]
    driver.call("world.remove_components", {"entity": entity, "components": [HELD]})
    def arrived():
        route = component(driver, "Actor", PLANNED_ROUTE)
        return route is None, lambda: f"still on its way: {driver.get('Actor', MOTION)}"

    driver.wait(arrived, "the player to walk its route", {"seconds": 10})
    there = driver.get("Actor", MOTION)["position"]
    print(f"walked the route to {there}")
    assert flat_distance(there, waypoints[-1]) < 0.25, f"stopped at {there}, not {waypoints[-1]}"
    driver.mode("Edit")


@stage("scenery")
def check_cutaways(driver):
    """In play, standing in the house in the playground's precinct (0, 0), its upper floor, on
    tier 2, is cut away, walls and floors, and the actor stays shown; back in editing, nothing
    is. Checked by eye in `cutaway.png`: the actor inside the open house, and outlines through
    any glass as rims only."""
    place(driver, INSIDE)
    driver.goto(INSIDE, 20.0)
    driver.expect("Actor", MOTION, {"grounded": True})
    assert hidden(driver) == ([], []), f"hidden in editing: {hidden(driver)}"
    driver.mode("Play")
    driver.frames(5)
    elements, floors = hidden(driver)
    print(f"cut away in the house: {len(elements)} elements, {len(floors)} floors")
    assert elements, "no element cut away over the actor"
    assert floors, "no floor cut away over the actor"
    assert driver.get("Actor", VISIBILITY) != "Hidden", "the player's actor is hidden"
    driver.screenshot("cutaway")
    driver.mode("Edit")
    driver.frames(5)
    assert hidden(driver) == ([], []), f"hidden after play: {hidden(driver)}"


@stage("actors")
def check_groups(driver):
    """Screenshots of each group of precinct actors (`GROUPS`)."""
    for name, (position, azimuth) in GROUPS.items():
        driver.goto(position, 20.0, azimuth=azimuth)
        driver.screenshot(name)
    # The view left the player behind, perhaps where the ground has unloaded, and the next reset
    # puts a new one where it stands.
    driver.goto(SPOT, 20.0)
    place(driver, SPOT)


def hidden(driver):
    """The scenery elements and floor regions whose `Visibility` is hidden, by entity."""
    rows = driver.call(
        "world.query",
        {"data": {"components": [NAME, VISIBILITY]}, "filter": {"with": [NAME, VISIBILITY]}},
    )
    found = {"SceneryElement": [], "FloorRegion": []}
    for row in rows:
        name = row["components"][NAME]
        if name in found and row["components"][VISIBILITY] == "Hidden":
            found[name].append(row["entity"])
    return found["SceneryElement"], found["FloorRegion"]


@stage("movement")
def check_bumping(driver):
    """The player's actor, travelling into a townsperson, shoves it aside (R23, R28):
    it stumbles, moves, and rests again, and the player goes on to its target. Made immovable, the
    townsperson holds, and the player is held off short of the target."""
    position, azimuth = GROUPS["townsfolk"]
    driver.goto(position, 12.0, azimuth=azimuth)
    rows = driver.call(
        "world.query", {"data": {"components": [NAME, MOTION]}, "filter": {"with": [HOME]}}
    )

    def away(row):
        return flat_distance(row["components"][MOTION]["position"], position)

    townsperson = min(rows, key=away)["components"][NAME]
    skeleton = f"{townsperson}/HumanoidArmature"
    wait_resting(driver, townsperson, True)
    stood = driver.get(townsperson, MOTION)["position"]
    # The player walks straight at the townsperson, out of the rank (which runs along z). Pushed
    # along the line between them, it slips aside, by an amount that varies from run to run.
    start = [stood[0] - 2.0, stood[1] + 0.5, stood[2]]
    target = [stood[0] + 2.0, stood[1], stood[2]]
    place(driver, start)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.set("Actor", TRAVEL, {"waypoints": [target], "speed": TROT})
    states = []
    shot = False
    while not travelling(driver)[0]:
        states.append(driver.get(skeleton, STATE))
        if not shot and states[-1] == "Stumble":
            driver.screenshot("bump")
            shot = True
        driver.seconds(0.05)
    print(f"{townsperson} while bumped: {states}")
    assert "Stumble" in states, f"{townsperson} never stumbled: {states}"
    gaits = {"Walk", "WalkFast", "Run"} & set(states)
    assert not gaits, f"{townsperson} walked while shoved: {states}"
    wait_resting(driver, townsperson, True)
    shoved = driver.get(townsperson, MOTION)["position"]
    print(f"{townsperson} shoved from {stood} to {shoved}")
    assert flat_distance(shoved, stood) > 0.01, f"{townsperson} not shoved: {shoved}"
    assert flat_distance(driver.get("Actor", MOTION)["position"], target) < 0.1

    # Immovable, the townsperson stays put, and the player walking at it slides round it, as round
    # a pillar, never through it: their two radii (0.6), less the overlap the push starts at (0.1),
    # the trot's settling (0.15) and the ease's lag. 0.27 m measured (PAN90).
    driver.set(townsperson, FOOTING, "Immovable")
    held = driver.get(townsperson, MOTION)["position"]
    start = [held[0] - 2.0, held[1] + 0.5, held[2] + 0.1]
    target = [held[0] + 2.0, held[1], held[2] + 0.1]
    place(driver, start)
    driver.expect("Actor", MOTION, {"grounded": True})
    driver.set("Actor", TRAVEL, {"waypoints": [target], "speed": TROT})
    nearest = math.inf
    while not travelling(driver)[0]:
        nearest = min(nearest, flat_distance(driver.get("Actor", MOTION)["position"], held))
        driver.seconds(0.05)
    stayed = driver.get(townsperson, MOTION)["position"]
    print(f"went round {townsperson}, nearest {nearest:.2f} m; it stayed at {stayed}")
    assert flat_distance(stayed, held) < 0.01, f"{townsperson} moved: {held} to {stayed}"
    assert nearest > 0.2, f"came within {nearest} m of {townsperson}"


def gait(driver):
    """The actor's animation state, and the playback speed of the clip with the most weight on
    its skeleton."""
    active = driver.get(SKELETON, PLAYER)["active_animations"]
    entries = active.items() if isinstance(active, dict) else active
    _, animation = max(entries, key=lambda entry: entry[1]["weight"])
    return driver.get(SKELETON, STATE), animation["speed"]


def expect_gait(driver, state, speed=None):
    found = gait(driver)
    print(f"gait: {found}")
    assert found[0] == state, f"state {found[0]}, not {state}: {found}"
    if speed is not None:
        assert found[1] == Between(speed - 0.1, speed + 0.1), f"speed {found[1]}, not {speed}"


def resting(driver, selector):
    """The `ActorResting` of the actor `selector` matches, or None."""
    entity = driver.select(selector)[0]
    found = driver.call(
        "world.get_components", {"entity": entity, "components": [RESTING], "strict": False}
    )["components"]
    return found.get(RESTING)


def wait_resting(driver, selector, expected):
    """Waits until the actor `selector` matches rests, or does not, and returns its
    `ActorResting`, or None."""

    def check():
        found = resting(driver, selector)
        done = (found is not None) == expected
        return done, lambda: f"{found} at {driver.get(selector, MOTION)}"

    state = "to rest" if expected else "not to rest"
    driver.wait(check, f"{selector} {state}", {"seconds": 5})
    return resting(driver, selector)


def wait_fallen(driver):
    """Waits until the actor has fallen half a metre below ground level (0), and returns its
    motion."""

    def check():
        motion = driver.get("Actor", MOTION)
        return motion["position"][1] < -0.5, lambda: f"{motion}"

    driver.wait(check, "the actor to fall", {"seconds": 5})
    return driver.get("Actor", MOTION)


def wait_put_back(driver):
    """Waits until the actor stands on the ground again, and returns its motion."""

    def check():
        motion = driver.get("Actor", MOTION)
        return motion["grounded"] and motion["position"][1] > -0.5, lambda: f"{motion}"

    driver.wait(check, "the actor to be put back", {"seconds": 5})
    return driver.get("Actor", MOTION)


def view_reaches(driver, position):
    """Waits until the view is within the camera's slack (0.25 m) of `position`."""

    def check():
        view = driver.get_resource(VIEW_READY, at="position")
        return flat_distance(view, position) < 0.3, lambda: f"view at {view}, not {position}"

    driver.wait(check, "the view to reach the actor", {"seconds": 3})


def travelling(driver):
    """For `wait`: done once the actor has no `TravelTo`."""
    entity = driver.select("Actor")[0]
    found = driver.call(
        "world.get_components", {"entity": entity, "components": [TRAVEL], "strict": False}
    )["components"]
    return TRAVEL not in found, lambda: f"{found} at {driver.get('Actor', MOTION)}"


@stage("navigation")
def check_nav_input(driver):
    # The navigation generator's tests read these precincts' input: the lair and the village, and
    # the goal lab, whose path stage's routes pass its bystanders. A parcel without terrain, as
    # under the lair, has no ground.
    lair = capture_nav_input(driver, 0, 0)
    assert lair["ground"] > 0 and lair["doors"] > 0, f"lair: {lair}"
    village = capture_nav_input(driver, 1, 0)
    assert village["ground"] > 0 and village["doors"] > 0, f"village: {village}"
    assert village["floors"] > 0, f"village: {village}"
    lab = capture_nav_input(driver, 0, 3)
    assert lab["ground"] > 0 and lab["doors"] > 0, f"lab: {lab}"


@stage("actors")
def check_exemplar_edit(driver):
    # An exemplar file edited on disk reaches the actors made from it, here the shopkeeper through
    # the base two up his chain, which is given health; put back, it is taken from him again.
    path = ASSETS / "exemplars/characters.exem.json"
    shopkeeper = "Actor:Shopkeeper"
    # The player too: the next reset puts a new one where it stands, which needs the ground there.
    driver.goto(SPOT, 20.0)
    place(driver, SPOT)
    driver.present(shopkeeper, timeout=WAIT)

    def has_health(expected):
        found = component(driver, shopkeeper, HEALTH_MAX)
        return found == expected, lambda: found

    driver.wait(lambda: has_health(None), "the shopkeeper without health", WAIT)
    original = path.read_bytes()
    catalog = json.loads(original)
    catalog["Proto.HumanoidMale"]["aspects"]["Health"] = {"max": 77}
    try:
        path.write_text(json.dumps(catalog, indent=2))
        driver.wait(lambda: has_health({"value": 77.0}), "health from the edited base", WAIT)
    finally:
        path.write_bytes(original)
    driver.wait(lambda: has_health(None), "the health gone again", WAIT)


@stage("actors")
def check_reload(driver):
    # A reloaded character file rebuilds the actors made from it, hair and sword included, rather
    # than Bevy respawning its scenes in place, which panicked on the sword's.
    reload(driver, "characters/humanoid-female.glb")
    driver.present("Actor/ActorFeature/HairPonyTail")
    driver.present("weapon.R/WieldedModel/Broadsword")
    driver.frames(10)
    skeletons = driver.select("Actor/hips")
    assert len(skeletons) == 1, f"{len(skeletons)} skeletons after the reload, not one"


@stage("actors")
def check_avatar(driver):
    # The player's character changes in place, and keeps its wounds and its sword. A path that
    # names no exemplar changes nothing.
    driver.goto(SPOT, 20.0)
    place(driver, SPOT)
    driver.set("Actor", HEALTH_STATE, 30.0, at="current")
    avatar = driver.get_resource(PLAYER_AVATAR, at="exemplar")
    driver.set_resource(PLAYER_AVATAR, "exemplars/characters.exem.json#", at="exemplar")
    driver.frames(10)
    driver.present("Actor/ActorBody/WithTunic")
    try:
        driver.set_resource(
            PLAYER_AVATAR, "exemplars/characters.exem.json#Proto.Reshari", at="exemplar"
        )
        driver.present("Actor/ActorBody/Reshari", timeout=WAIT)
        driver.absent("Actor/ActorBody/WithTunic")
        assert driver.get("Actor", HEALTH_STATE, at="current") == 30.0, "the wounds healed"
        driver.present("weapon.R/WieldedModel/Broadsword")
        driver.frames(10)
        driver.screenshot("reshari_player")
    finally:
        driver.set_resource(PLAYER_AVATAR, avatar, at="exemplar")
    driver.present("Actor/ActorBody/WithTunic", timeout=WAIT)
    driver.set("Actor", HEALTH_STATE, 50.0, at="current")


@stage("actors")
def check_despawn(driver):
    # A precinct's actors despawn with it, and its colliders go too. The player stands in it, so
    # the ground under it is no longer built: it holds where it is, still resting as of before.
    # The last stage, as it despawns the precinct behind the cache, which no reset undoes.
    driver.goto(SPOT, 20.0)
    place(driver, SPOT)
    driver.expect("Actor", MOTION, {"grounded": True})
    before = wait_resting(driver, "Actor", True)["collider_changes"]
    stood = driver.get("Actor", MOTION)["position"]
    driver.call("world.despawn_entity", {"entity": driver.select(FIRST_PRECINCT)[0]})
    driver.absent("Actor:Shopkeeper")
    driver.frames(10)
    after = resting(driver, "Actor")
    assert after and after["collider_changes"] == before, f"rested again without ground: {after}"
    moved = driver.get("Actor", MOTION)["position"]
    assert moved == stood, f"moved from {stood} to {moved} without ground"
