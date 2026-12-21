"""Combat's rules, against the four henchmen at `playground.arena`, in precinct (1, 3).

    bevy-remote-driver plans/combat.py

- Aggro: walking within a henchman's aggro radius gives him threat, which starts combat.
- Standing: nothing moves, counts or loses health while the player stands.
- The circle: two henchmen are engaged at a time, and only they count beats.
- Beats: each Strike passes one beat, and the player loses health exactly when a count fills, by
  its move's damage. Each count shows as notches. Checked by eye in `notches.png`: over each
  henchman who has committed, a row of notches, gold up to his count.
- Screens: the character menu, opened as a Strike plays out, stops the clock.
- Held blows: a blow whose count fills with the player out of reach waits, and lands once they
  come back into reach. Checked by eye in `held.png`: a full row of notches over the one who waits.
- Kiting: walking away, the two engaged follow abreast, and the two waiting stay farther back.
  Checked by eye in `kiting.png`.
- Starting over: a dead player cannot walk, and F5 puts the fight back as it began.

Which moves come is a draw, so it reads the counts rather than expecting any.
"""

import math

from _editor import MOTION, NAME, by_name
from _panoply_driver import PanoplyDriver, Stages

BIN = "panoply"
DRIVER = PanoplyDriver
CLOCK = "panoply_actors::combat_clock::CombatClock"
WIND_UP = "panoply_actors::combat_moves::WindUp"
LANDED = "panoply_actors::combat_moves::LandedBlow"
HEALTH_STATE = "panoply_actors::health::HealthState"
THREAT = "panoply_actors::threat::PlayerThreat"
ENGAGED = "panoply_actors::combat_circle::Engaged"
COMBAT_MODE = "panoply_actors::threat::CombatMode"
PLAYER_TARGET = "panoply_actors::target::PlayerTarget"
COLLISION_SIZE = "panoply_actors::actor_aspect::CollisionSize"
ACTOR_SCALE = "panoply_actors::actor_aspect::ActorScale"
TURN_TO = "panoply_actors::actor_travel::TurnTo"
# Where the henchmen are placed, two in front and two behind, and the player south of the waypoint,
# out of their aggro radius (4 m) and in line with the nearer west one, so that walking north faces
# him for E.
PLACED = [[110.0, 0.0, 244.0], [112.0, 0.0, 244.0], [110.0, 0.0, 246.0], [112.0, 0.0, 246.0]]
START = [110.0, 0.2, 239.0]
# How many the circle holds.
PLACES = 2
# The player's health and a henchman's.
FULL = 50.0
WAIT = {"seconds": 30}

stage = Stages()


def run(driver):
    driver.present("PrimaryCamera")
    driver.present("Actor/ActorBody", timeout=WAIT)
    driver.goto(START, 12.0, azimuth=0.0)
    stage.run(driver)
    driver.exits("Escape")


def flat_distance(a, b):
    return math.hypot(a[0] - b[0], a[2] - b[2])


def foes(driver):
    """The henchmen's rows, in the order of their entities."""
    rows = by_name(
        driver, "Actor:Henchman", [MOTION, WIND_UP, LANDED, HEALTH_STATE, THREAT, ENGAGED]
    )
    return sorted(rows, key=lambda row: row["entity"])


def engaged(foe):
    return ENGAGED in foe["components"]


def body_radius(driver):
    """The player's, which a foe's reach is to."""
    rows = by_name(driver, "Actor", [COLLISION_SIZE, ACTOR_SCALE])
    player = next(row for row in rows if row["components"][NAME] == "Actor")["components"]
    size = player.get(COLLISION_SIZE, {"radius": 0.5})
    return size["radius"] * newtype(player.get(ACTOR_SCALE, 1.0))


def reach_gap(driver, foe, stood):
    """How far `foe` must reach to strike the player standing at `stood`: to their body."""
    return flat_distance(position(foe), stood) - body_radius(driver)


def face_engaged(driver):
    """Turns the player in place to face the nearest engaged henchman, as the game turns actors."""
    stood = player_position(driver)
    foe = min(
        (foe for foe in foes(driver) if engaged(foe)),
        key=lambda foe: flat_distance(position(foe), stood),
    )
    at = position(foe)
    heading = math.atan2(at[0] - stood[0], at[2] - stood[2])
    driver.call(
        "world.insert_components",
        {
            "entity": driver.select("Actor")[0],
            "components": {TURN_TO: {"heading": heading, "brisk": True}},
        },
    )

    def turned():
        facing = driver.get("Actor", MOTION)["facing"]
        off = abs((facing - heading + math.pi) % math.tau - math.pi)
        return off < 0.05, lambda: f"facing {facing}, toward {heading}"

    driver.wait(turned, "the player to face an engaged henchman", {"seconds": 5})


def check_circle(rows):
    """At most `PLACES` engaged, and none counting but them."""
    held = [foe["entity"] for foe in rows if engaged(foe)]
    assert len(held) <= PLACES, f"{len(held)} engaged: {rows}"
    counting = [foe["entity"] for foe in rows if wind_up(foe) and not engaged(foe)]
    assert not counting, f"waiting, yet counting: {counting}"


def wind_up(foe):
    return foe["components"].get(WIND_UP)


def position(foe):
    return foe["components"][MOTION]["position"]


def player_position(driver):
    return driver.get("Actor", MOTION)["position"]


def put_player(driver, position):
    """Sets the player down at `position`, falling from there."""
    motion = driver.get("Actor", MOTION)
    motion.update(position=position, previous=position, vertical_speed=0.0, grounded=False)
    driver.set("Actor", MOTION, motion)
    driver.expect("Actor", MOTION, {"grounded": True})


def player_health(driver):
    return driver.get("Actor", HEALTH_STATE)["current"]


def set_health(driver, entity, current):
    driver.call(
        "world.insert_components",
        {"entity": entity, "components": {HEALTH_STATE: {"current": current}}},
    )


def heal_all(driver):
    """So that the fight lasts as long as the checks do."""
    for entity in [driver.select("Actor")[0], *(foe["entity"] for foe in foes(driver))]:
        set_health(driver, entity, FULL)


def clock(driver):
    return driver.get_resource(CLOCK)


def newtype(value):
    return value[0] if isinstance(value, list) else value


def wait_played_out(driver):
    """Waits until the player's action has played out, and its beat has been passed."""

    def check():
        found = clock(driver)
        return found["action_left"] <= 0.0, lambda: f"{found}"

    driver.wait(check, "the Strike to play out", {"seconds": 5})
    driver.frames(3)


def walk_until(driver, done, what):
    """Holds W until `done()`."""
    driver.press("KeyW")
    try:
        driver.wait(done, what, {"seconds": 10})
    finally:
        driver.release("KeyW")
    driver.frames(10)


def start_fight(driver):
    """From Edit, starts play and walks at the nearer henchmen until all have threat and one is in
    reach."""
    driver.goto(START, 12.0, azimuth=0.0)
    put_player(driver, START)
    driver.mode("Play")
    driver.wait(
        lambda: (len(foes(driver)) == len(PLACED), lambda: f"{len(foes(driver))} henchmen"),
        "every henchman",
        WAIT,
    )
    # A stage before may have ended with the player dead, under every blow held landing at once.
    heal_all(driver)
    assert not newtype(driver.get_resource(COMBAT_MODE)), "in combat out of the aggro radius"

    def met():
        rows, stood = foes(driver), player_position(driver)
        noticed = [THREAT in foe["components"] for foe in rows]
        gap = min(reach_gap(driver, foe, stood) for foe in rows)
        return all(noticed) and gap < 1.4, lambda: f"threat {noticed}, the nearest {gap} m off"

    walk_until(driver, met, "every henchman to notice the player, and one to be met")
    assert newtype(driver.get_resource(COMBAT_MODE)), "not in combat with threat near"
    held = sum(engaged(foe) for foe in foes(driver))
    assert held == PLACES, f"{held} engaged of {len(PLACED)} with threat"


def strike(driver):
    """Strikes the target, and checks the one beat it passes against the counts before it."""
    heal_all(driver)
    before, beat, stood = foes(driver), clock(driver)["beat"], player_position(driver)
    due = sum(
        wind["blow"]["damage"]
        for foe in before
        if (wind := wind_up(foe))
        and wind["count"] + 1 >= wind["blow"]["beats"]
        and reach_gap(driver, foe, stood) <= wind["blow"]["reach"]
    )
    driver.key("Digit1")
    driver.frames(3)
    assert clock(driver)["action_left"] > 0.0, "the Strike did not start"
    wait_played_out(driver)
    assert clock(driver)["beat"] == beat + 1, f"beat {beat} to {clock(driver)['beat']}"
    lost = FULL - player_health(driver)
    assert lost == due, f"lost {lost}, where the filled counts deal {due}: {before}"
    check_circle(foes(driver))
    return lost


def beats_left(foe):
    wind = wind_up(foe)
    return wind["blow"]["beats"] - wind["count"] if wind else math.inf


@stage
def check_fight(driver):
    start_fight(driver)

    # Standing, nothing happens.
    before, beat, health = foes(driver), clock(driver), player_health(driver)
    driver.seconds(2.0)
    after = foes(driver)
    assert clock(driver) == beat, f"the clock went from {beat} to {clock(driver)}"
    assert player_health(driver) == health, "health lost while standing"
    for was, now in zip(before, after):
        assert wind_up(was) == wind_up(now), f"counted while the player stood: {was} to {now}"
        moved = flat_distance(position(was), position(now))
        assert moved < 0.01, f"moved {moved} m while the player stood"

    # E targets the one faced; the engaged stand to either side, so the player turns to one first.
    # Strikes then pass a beat each, until one has been answered and a count is near its end.
    face_engaged(driver)
    driver.key("KeyE")
    driver.frames(3)
    assert newtype(driver.get_resource(PLAYER_TARGET)) not in (None, "None"), "E targeted no one"
    lost = 0.0
    for _ in range(25):
        lost += strike(driver)
        if lost > 0 and min(map(beats_left, foes(driver))) <= 2:
            break
    else:
        raise AssertionError(f"25 Strikes, and {lost} health lost")

    # The row of a blow just landed has gone, leaving those committed to.
    driver.seconds(0.5)
    counts = [wind for foe in foes(driver) if (wind := wind_up(foe))]
    filled = len(driver.select("Nameplate/Notches/NotchFilled"))
    empty = len(driver.select("Nameplate/Notches/NotchEmpty"))
    expected = sum(wind["count"] for wind in counts)
    total = sum(wind["blow"]["beats"] for wind in counts)
    assert (filled, filled + empty) == (expected, total), f"{filled} + {empty} notches: {counts}"
    driver.screenshot("notches")

    # Out of reach of both, walking away: the count fills, and the blow waits.
    heal_all(driver)
    due = min(foes(driver), key=beats_left)
    landed = due["components"].get(LANDED)
    east = max(position(foe)[0] for foe in foes(driver)) + 3.0
    away = [east, 0.2, position(due)[2]]
    # It turns the camera, for W to walk east; in play it follows the player, so is not waited for.
    driver.goto(away, 12.0, azimuth=math.pi / 2, wait=False)
    put_player(driver, away)

    def now_due():
        return next(foe for foe in foes(driver) if foe["entity"] == due["entity"])

    def ready():
        return beats_left(now_due()) == 0, lambda: f"{now_due()}"

    walk_until(driver, ready, "the count to fill out of reach")
    assert player_health(driver) == FULL, f"hit out of reach: {player_health(driver)} health"
    assert now_due()["components"].get(LANDED) == landed, "swung out of reach"
    driver.screenshot("held")

    # Backing into reach, the blow held ready lands.
    def landed_now():
        found = now_due()["components"].get(LANDED)
        return found != landed, lambda: f"{now_due()}, the player at {player_position(driver)}"

    driver.press("KeyS")
    try:
        driver.wait(landed_now, "the held blow to land", {"seconds": 10})
    finally:
        driver.release("KeyS")
    assert player_health(driver) < FULL, "the held blow landed without harm"


@stage
def check_screen(driver):
    """The character menu, opened as a Strike plays out, stops the clock until it closes."""
    driver.mode("Edit")
    start_fight(driver)
    face_engaged(driver)
    driver.key("KeyE")
    driver.frames(3)
    heal_all(driver)
    driver.key("Digit1")
    driver.key("KeyI")
    driver.present("CharacterMenu")
    driver.frames(3)
    held = clock(driver)
    assert held["action_left"] > 0.0, f"the Strike played out before the menu opened: {held}"
    driver.seconds(1.5)
    assert clock(driver) == held, f"the clock went from {held} to {clock(driver)} behind the menu"
    driver.key("KeyI")
    driver.absent("CharacterMenu")
    wait_played_out(driver)


@stage
def check_kiting(driver):
    """Walking away, the two engaged follow abreast, not one behind the other, and the two waiting
    stay farther back."""
    driver.mode("Edit")
    start_fight(driver)
    began = clock(driver)["beat"]

    def walked():
        # Healed as it goes, since blows held land as the engaged catch up.
        heal_all(driver)
        beats = clock(driver)["beat"] - began
        return beats >= 6, lambda: f"{beats} beats walked"

    driver.press("KeyS")
    try:
        driver.wait(walked, "six beats of walking away", {"seconds": 15})
    finally:
        driver.release("KeyS")
    driver.frames(10)
    rows, stood = foes(driver), player_position(driver)
    check_circle(rows)
    near = [foe for foe in rows if engaged(foe)]
    far = [foe for foe in rows if not engaged(foe)]
    assert len(near) == PLACES, f"{len(near)} engaged: {rows}"

    def bearing(foe):
        at = position(foe)
        return math.atan2(at[2] - stood[2], at[0] - stood[0])

    apart = abs((bearing(near[1]) - bearing(near[0]) + math.pi) % math.tau - math.pi)
    assert apart > math.radians(30), f"the engaged {math.degrees(apart):.0f}° apart: {near}"
    nearest_waiting = min(flat_distance(position(foe), stood) for foe in far)
    farthest_engaged = max(flat_distance(position(foe), stood) for foe in near)
    assert nearest_waiting > farthest_engaged, (
        f"a waiting henchman {nearest_waiting:.2f} m off, an engaged {farthest_engaged:.2f} m"
    )
    driver.screenshot("kiting")


@stage
def check_start_over(driver):
    """Dead, the player does not walk. F5 puts the fight back as it began, standing."""
    set_health(driver, driver.select("Actor")[0], 0.0)
    driver.frames(10)
    fell = player_position(driver)
    driver.press("KeyW")
    driver.seconds(1.0)
    driver.release("KeyW")
    moved = flat_distance(fell, player_position(driver))
    assert moved < 0.05, f"walked {moved} m, dead"

    driver.key("F5")
    driver.seconds(0.5)
    assert player_health(driver) == FULL, f"{player_health(driver)} health after F5"
    for foe in foes(driver):
        assert foe["components"][HEALTH_STATE]["current"] == FULL, f"not healed: {foe}"
        assert wind_up(foe) is None, f"still committed: {foe}"
        off = min(flat_distance(position(foe), placed) for placed in PLACED)
        assert off < 0.05, f"{off} m from where he is placed: {foe}"
    gap = min(flat_distance(player_position(driver), placed) for placed in PLACED)
    assert 3.0 < gap < 4.2, f"the player {gap} m off, not where combat began"
    assert clock(driver)["beat"] == 0, f"{clock(driver)} after F5"
    assert newtype(driver.get_resource(PLAYER_TARGET)) in (None, "None"), "a target after F5"
    driver.mode("Edit")
