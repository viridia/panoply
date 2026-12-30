"""Portals: the view through an aperture, at the playground's mine entrance, whose far end is its
pair 26 m east, and at the stone portal near the origin, open from both sides.

    bevy-remote-driver plans/portals.py

Saves `mine_portal.png` with the view through the portal, `mine_portal_gizmos.png` with the Show
menu's Portals on, and `mine_no_portal.png` with the portal camera switched off: compared with
`mine_portal.png`, the main view's shadows must not change, since the portal camera's shadow pass
reuses the primary camera's shadow map layers. `stone_from_south.png` and `stone_from_north.png`
look through the stone portal from either side.

Then the player walks through the mine portal, within its realm, and through the kreekin cave's, from
`holm-overland` into `holm-underground`: `crossed_mine.png` and `crossed_cave.png`.
"""

from math import hypot, pi

from _panoply_driver import PanoplyDriver

BIN = "panoply"
DRIVER = PanoplyDriver
TAGS = ["rendering"]

MOTION = "panoply_actors::actor_physics::ActorMotion"
VIEW_READY = "panoply_editor::diagnostics::view_ready::ViewReady"
CAMERA = "bevy_camera::camera::Camera"
DEBUG_VIEWS = "panoply_editor::debug_views::DebugViews"
PORTAL_CAMERA = "PortalCamera:playground.mine.1"

# The ground under the aperture of the mine entrance `playground.mine.1` (precinct p001-p002), open
# from +x, whose target is its pair `playground.mine.2`.
MINE = [67.5, 0.0, 163.0]
# Facing -x, so the camera is on the aperture's open side.
FACING_WEST = 3 * pi / 2

# The ground under the aperture of the stone portal `playground.portal` (p000-p000), open from both
# sides, its aperture facing -z; its target is across the playground at (45.5, 0.75, 35.5).
STONE = [21.5, -1.98, 3.5]
STONE_CAMERA = "PortalCamera:playground.portal"

# In front of the mine entrance, and the ground under its pair's aperture, 26 m east.
BEFORE_MINE = [70.0, 0.5, 163.0]
BEYOND_MINE = [92.5, 0.0, 157.0]
# West of `cave.kreekin.entrance` in holm-overland, and the ground under its far end.
BEFORE_CAVE = [548.0, 0.5, 1049.25]
BEYOND_CAVE = [553.75, 0.0, 1047.5]


def run(driver):
    driver.caption("mine portal")
    driver.present("PrimaryCamera")
    driver.goto(MINE, 11.0, FACING_WEST)
    driver.present(PORTAL_CAMERA)
    # Its pair, open toward the camera but behind it, has no camera.
    driver.absent("PortalCamera:playground.mine.2", {"frames": 0})
    driver.frames(4)
    driver.screenshot("mine_portal")

    driver.set_resource(DEBUG_VIEWS, True, at="portals")
    driver.frames(2)
    driver.screenshot("mine_portal_gizmos")
    driver.set_resource(DEBUG_VIEWS, False, at="portals")

    # The same view without the portal camera's passes, its shadow pass among them.
    driver.set(PORTAL_CAMERA, CAMERA, False, at="is_active")
    driver.frames(4)
    driver.screenshot("mine_no_portal")

    driver.caption("facing away")
    # From the closed side, the portal shows nothing, and its view ends.
    driver.goto(MINE, 11.0, pi / 2)
    driver.absent(PORTAL_CAMERA)

    driver.caption("stone portal")
    # Open from both sides: a view from each.
    for azimuth, name in [(0.0, "stone_from_south"), (pi, "stone_from_north")]:
        driver.goto(STONE, 11.0, azimuth)
        driver.present(STONE_CAMERA)
        # The far end loads once the portal is near; ViewReady does not wait for it.
        driver.frames(30)
        driver.screenshot(name)

    driver.mode("Play")
    driver.caption("cross the mine portal")
    cross(driver, "playground", BEFORE_MINE, FACING_WEST, "playground", BEYOND_MINE)
    driver.screenshot("crossed_mine")
    driver.caption("cross into the kreekin cave")
    cross(driver, "holm-overland", BEFORE_CAVE, pi / 2, "holm-underground", BEYOND_CAVE)
    driver.screenshot("crossed_cave")
    driver.mode("Edit")
    driver.exits("Escape")


def flat_distance(a, b):
    return hypot(a[0] - b[0], a[2] - b[2])


def cross(driver, realm, before, azimuth, far_realm, beyond):
    """Walks the player from `before`, in `realm`, through a portal ahead of them, and checks that
    they come out within 2 m of `beyond`, in `far_realm`, the view with them, and walk on."""
    # In play the view follows the actor, so `goto`'s own wait, for a view just at the spot, would
    # not end.
    driver.goto(before, 11.0, azimuth, realm=realm, wait=False)

    def motion():
        entity = driver.select("Actor")[0]
        found = driver.call(
            "world.get_components", {"entity": entity, "components": [MOTION], "strict": False}
        )["components"]
        return found.get(MOTION)

    def landed():
        now = motion()
        there = now is not None and flat_distance(now["position"], before) < 0.1
        return there and now["grounded"], lambda: f"{now}"

    driver.wait(landed, "the actor to land before the portal", {"seconds": 30})

    def crossed():
        now, view = motion(), driver.get_resource(VIEW_READY)
        there = (
            view["realm"] == far_realm
            and flat_distance(now["position"], beyond) < 2.0
            and flat_distance(view["position"], beyond) < 5.0
        )
        return there, lambda: f"{now}, the view {view}"

    driver.press("KeyW")
    try:
        driver.wait(crossed, f"the actor to cross into {far_realm}", {"seconds": 5})
        driver.seconds(0.2)
    finally:
        driver.release("KeyW")
    there, found = crossed()
    assert there, f"did not stay across: {found()}"
    now = motion()
    print(f"crossed to {far_realm}: {now}")
    assert now["grounded"], f"not on the ground there: {now}"
