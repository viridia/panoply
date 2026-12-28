"""Combat's rules, against the four henchmen at `playground.arena`, in precinct (1, 3).

    bevy-remote-driver plans/combat.py

- Aggro: walking within a henchman's aggro radius gives him threat, which starts combat.
- Standing: nothing counts or loses health while the player stands, and nothing moves once the foes
  have finished the beat under way.
- The circle: two henchmen are engaged at a time, and only they count beats.
- Beats: each Strike passes one beat, and the player loses health exactly when a count fills, by
  its move's damage. Each engaged henchman has a health bar, though unhurt, and his count shows as
  orbs over it. Checked by eye in `orbs.png`: an arc of glass orbs along each bar's curve,
  blue up to one past his count and dark beyond.
- Hit reactions: a henchman struck twice plays two different hit clips.
- Thrust: it lands as its two beats end, or an Overhead interrupts it. Checked by eye in
  `thrust.png`.
- Defenses: a blow due next is guarded, which takes 70% off it, and another dodged, which avoids
  it, the dodge then taking some beats to recover. Checked by eye in `parry.png`: the player's
  weapon, or fists, up against the henchman's swing, a dagger in a burst at the right end of his
  health bar, and past the bar's dingbat the fifth slot, orange to red, where `orbs.png` has it gray;
  in `dodge.png`: the player in the air or down
  low as it passes, and the bar's third slot dark, with a 4 on it; and in `recovering.png`: a 3, and
  a quarter of the dark gone, clockwise from the top.
- The riposte: a guarded blow lights it, and marks those who struck as open; it hits one of them,
  once, and the marks go.
- The log: it is on throughout, and tells of the guarded blow who struck it and what the guard took
  off. If the plan fails, its last beats are printed.
- Screens: the character menu, opened as a Strike plays out, stops the clock.
- Held blows: a blow whose count fills with the player out of reach waits, and lands once they
  come back into reach. Checked by eye in `held.png`: a full arc of orbs over the one who waits,
  the last amber, with a glow.
- Kiting: walking away, the two engaged follow abreast, and the two waiting stay farther back.
  Checked by eye in `kiting.png`.
- Sidestepping: an engaged henchman off to the side of his stand steps across to it, facing the
  player. Checked by eye in `sidestep.png`.
- Starting over: a dead player cannot walk, and F5 puts the fight back as it began. Checked by eye:
  the gauge on the player's portrait has a little liquid in `barely_alive.png`, and none in
  `dead.png`.
- The approach: after F5 the player stands still, and two henchmen come up to them with no beat
  passed and no health lost. Checked by eye in `approach.png`: one henchman before the player, and
  another at most a few steps short.
- The arena, in the same precinct: a trial, begun by its action's name, puts foes in the ring, who
  fight once the player walks in; the master of ceremonies offers no other until they are dead, and
  their bodies stay until the next, begun in conversation. Checked by eye in `trial.png`: two
  henchmen in the ring, facing the player.

- Armatures: before its first stage, it fails if an armature with combat moves is not listed in
  `ARMATURES`, whose fights are `species.py`'s.

Which moves come is a draw, so it reads the counts rather than expecting any.
"""

import json
import math
from pathlib import Path

from _editor import MOTION, NAME, by_name
from _panoply_driver import PanoplyDriver, Stages

BIN = "panoply"
DRIVER = PanoplyDriver
BAR_SLOT = "panoply_actors::action_bar::BarSlot"
CLOCK = "panoply_actors::combat_clock::CombatClock"
WIND_UP = "panoply_actors::combat_moves::WindUp"
LANDED = "panoply_actors::combat_moves::LandedBlow"
ORBS = "panoply_actors::wind_up_orbs::WindUpOrbs"
MARK = "panoply_actors::foe_mark::FoeMarkIcon"
HEALTH_STATE = "panoply_actors::health::HealthState"
THREAT = "panoply_actors::threat::PlayerThreat"
ENGAGED = "panoply_actors::combat_circle::Engaged"
STAND = "panoply_actors::combat_circle::CircleStand"
COMBAT_MODE = "panoply_actors::threat::CombatMode"
PLAYER_TARGET = "panoply_actors::target::PlayerTarget"
PLAYER_SKILLS = "panoply_actors::player_skills::PlayerSkills"
COLLISION_SIZE = "panoply_actors::actor_aspect::CollisionSize"
ACTOR_SCALE = "panoply_actors::actor_aspect::ActorScale"
TURN_TO = "panoply_actors::actor_travel::TurnTo"
INTENT = "panoply_actors::actor_control::ActorIntent"
IDLE = "panoply_actors::actor_animation::ActorIdle"
ANIMATION_STATE = "panoply_actors::actor_animation::ActorAnimationState"
PLAY_CLIP = "panoply_actors::actor_animation::PlayClip"
HIT_REACTION = "panoply_actors::hit_reaction::HitReaction"
# Where the henchmen are placed, two in front and two behind, and the player south of the waypoint,
# out of their aggro radius (4 m) and in line with the nearer west one, so that walking north faces
# him for E.
PLACED = [[110.0, 0.0, 244.0], [112.0, 0.0, 244.0], [110.0, 0.0, 246.0], [112.0, 0.0, 246.0]]
START = [110.0, 0.2, 239.0]
# Before the master of ceremonies, who faces -z, within the interaction probe's 1.5 m of him; and in
# the ring's near side behind him, out of its foes' aggro radius.
BEFORE_MASTER = [85.54, 0.2, 206.3]
RINGSIDE = [87.5, 0.2, 209.5]
MASTER = "Actor:lab.arena.mc"
TRIAL_FOE = "panoply_actors::trial::TrialFoe"
INTERACTION_DISABLED = "bevy_ui::interaction_states::InteractionDisabled"
TEXT = "bevy_ui::widget::text::Text"
# How many the circle holds.
PLACES = 2
# The player's health and a henchman's.
FULL = 50.0
# What the checks give the player instead, more than two Overheads at once take, 80.
HARDY = 200.0
WAIT = {"seconds": 30}
ASSETS = Path(__file__).resolve().parent.parent / "assets"
CHARACTERS = "exemplars/characters.exem.json"
# The clips file of each armature with combat moves, and the stage of `species.py` that fights it,
# which begins the trial `three_<stage>`; none for the henchmen's, whom this plan fights.
ARMATURES = {
    "characters/humanoid-armature.glb": None,
    "characters/reshari.glb": "reshari",
    "characters/kreekin.glb": "kreekin",
    "characters/dabori.glb": "dabori",
}

stage = Stages()


def run(driver):
    check_armatures_listed()
    driver.present("PrimaryCamera")
    driver.present("Actor/ActorBody", timeout=WAIT)
    driver.goto(START, 12.0, azimuth=0.0)
    with driver.combat_logged():
        stage.run(driver)
    # In play, Escape lets go of the target, or opens the system menu.
    driver.mode("Edit")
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


def how_he_stands(driver, foe):
    """`foe`'s beats left, distance to reach the player, and angle off facing them, to print."""
    stood, at = player_position(driver), position(foe)
    heading = math.atan2(stood[0] - at[0], stood[2] - at[2])
    facing = foe["components"][MOTION]["facing"]
    off = math.degrees((facing - heading + math.pi) % math.tau - math.pi)
    return f"{beats_left(foe)} beats left, {reach_gap(driver, foe, stood):.2f} m, {off:.0f}° off"


def face_engaged(driver, rows=None):
    """Turns the player in place to face the nearest engaged henchman, or the nearest engaged of
    `rows`, as the game turns actors."""
    stood = player_position(driver)
    foe = min(
        (foe for foe in rows or foes(driver) if engaged(foe)),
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


def beats(wind):
    """The beats a committed foe's skill counts."""
    return wind["skill"]["price"]["Beats"]


def damage(wind):
    effects = wind["skill"]["effects"]
    return sum(effect["Damage"]["amount"] for effect in effects if "Damage" in effect)


def due_in(driver, count):
    """The committed foes whose blows land on the `count`th beat from now, if they are in reach."""
    stood = player_position(driver)
    return [
        foe
        for foe in foes(driver)
        if (wind := wind_up(foe))
        and max(beats(wind) - wind["count"], 1) == count
        and reach_gap(driver, foe, stood) <= wind["skill"]["target"]["Foe"]["reach"]
    ]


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
    set_health(driver, driver.select("Actor")[0], HARDY)
    for foe in foes(driver):
        set_health(driver, foe["entity"], FULL)


def clock(driver):
    return driver.get_resource(CLOCK)


def newtype(value):
    return value[0] if isinstance(value, list) else value


def wait_played_out(driver):
    """Waits until the player's action has played out, and its beat has been passed."""

    def check():
        found = clock(driver)
        held = found["held_by"] not in (None, "None")
        return found["action_left"] <= 0.0 and not held, lambda: f"{found}"

    driver.wait(check, "the player's action to play out", {"seconds": 5})
    driver.frames(3)


def wait_foes_still(driver):
    """Waits until the foes have moved for all of the beat under way, as they do past the player's
    stopping, so that none comes into reach unseen."""

    def check():
        found = clock(driver)
        return found["foe_secs"] <= 0.0, lambda: f"{found}"

    driver.wait(check, "the foes to finish their beat", {"seconds": 5})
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
    """From Edit, starts play and walks at the nearer henchmen until all have threat and the engaged
    are in reach, each committed to a blow."""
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
        # Both, or one still closing could land a blow that was out of reach as an action began.
        gap = max((reach_gap(driver, foe, stood) for foe in rows if engaged(foe)), default=math.inf)
        return all(noticed) and gap < 1.4, lambda: f"threat {noticed}, the engaged {gap} m off"

    walk_until(driver, met, "every henchman to notice the player, and the engaged to close")
    assert newtype(driver.get_resource(COMBAT_MODE)), "not in combat with threat near"
    rows = foes(driver)
    held = sum(engaged(foe) for foe in rows)
    assert held == PLACES, f"{held} engaged of {len(PLACED)} with threat"
    idle = [foe["entity"] for foe in rows if engaged(foe) and not wind_up(foe)]
    assert not idle, f"engaged, yet committed to no move: {idle}"


def how_target_is(driver):
    """The player's target, and each henchman's distance from their center to his body, which a
    Strike must reach, to print."""
    stood, radius = player_position(driver), body_radius(driver)
    gaps = [
        f"{foe['entity']}{' engaged' if engaged(foe) else ''}"
        f" {flat_distance(position(foe), stood) - radius:.2f} m"
        for foe in foes(driver)
    ]
    target = newtype(driver.get_resource(PLAYER_TARGET))
    return f"target {target} of {gaps}, {player_health(driver)} health, {clock(driver)}"


def use_slot(driver, key):
    """Presses a slot's key as the player stands, and checks that its skill was used: it is under
    way, or a beat has passed, as none does otherwise. A guard lasts only to the end of the beat it
    is used in, which the walk before may have left nearly over."""
    beat = clock(driver)["beat"]
    driver.key(key)
    driver.frames(3)
    found = clock(driver)
    acting = found["action_left"] > 0.0 or found["held_by"] not in (None, "None")
    assert acting or found["beat"] > beat, f"{key} did not start: {how_target_is(driver)}"


def strike(driver):
    """Strikes the target, and checks the one beat it passes against the counts before it."""
    wait_foes_still(driver)
    heal_all(driver)
    before, beat = foes(driver), clock(driver)["beat"]
    due = sum(damage(wind_up(foe)) for foe in due_in(driver, 1))
    use_slot(driver, "Digit1")
    wait_played_out(driver)
    assert clock(driver)["beat"] == beat + 1, f"beat {beat} to {clock(driver)['beat']}"
    lost = HARDY - player_health(driver)
    assert lost == due, f"lost {lost}, where the filled counts deal {due}: {before}"
    check_circle(foes(driver))
    return lost


def struck_clip(driver, target):
    """Strikes, and returns the hit clip the henchman `target` plays, or `None` if he only flinches,
    as one whose own swing has yet to connect does."""
    wait_foes_still(driver)
    heal_all(driver)
    use_slot(driver, "Digit1")
    clip = None
    # A swing connects within 0.42 s, and a hit clip lasts at least 0.33 s.
    for _ in range(15):
        rows = by_name(driver, "Actor:Henchman", [HIT_REACTION])
        row = next(row for row in rows if row["entity"] == target)
        found = row["components"].get(HIT_REACTION, {}).get("clip")
        if found not in (None, "None"):
            clip = found
            break
        driver.seconds(0.05)
    wait_played_out(driver)
    return clip


def check_hit_clips(driver):
    """The target, struck a few times, plays two different clips. That none comes twice running is
    for `cargo test`: a clip can outlast the beat, and be read again on the next strike."""
    target = newtype(driver.get_resource(PLAYER_TARGET))
    clips = []
    while len(set(clips) - {None}) < 2:
        assert len(clips) < 12, f"struck {len(clips)} times, he played {clips}"
        clips.append(struck_clip(driver, target))


def check_thrust(driver):
    """A thrust at the target takes two beats, and lands its 25 as they end, unless an Overhead lands
    on the player first and interrupts it. Checked by eye in `thrust.png`: the player winding up."""
    wait_foes_still(driver)
    heal_all(driver)
    beat, logged = clock(driver)["beat"], len(driver.combat_log())
    use_slot(driver, "Digit2")
    driver.screenshot("thrust")
    wait_played_out(driver)
    passed = clock(driver)["beat"] - beat
    player = driver.select("Actor")[0]
    dealt = [
        blow["amount"]
        for blow in driver.combat_events("HealthLost", since=logged)
        if blow["striker"]["entity"] == player
    ]
    if driver.combat_events("SkillInterrupted", since=logged):
        assert not dealt and passed <= 2, f"interrupted, yet dealt {dealt} in {passed} beats"
    else:
        assert (dealt, passed) == ([25.0], 2), f"the thrust dealt {dealt} in {passed} beats"


def beats_left(foe):
    wind = wind_up(foe)
    return beats(wind) - wind["count"] if wind else math.inf


@stage
def check_fight(driver):
    start_fight(driver)

    # Standing, nothing happens, once the foes have finished their beat, and anyone the player walked
    # into has been pushed clear.
    driver.seconds(1.0)
    before, beat, health = foes(driver), clock(driver), player_health(driver)
    driver.seconds(2.0)
    after = foes(driver)
    assert clock(driver) == beat, f"the clock went from {beat} to {clock(driver)}"
    assert player_health(driver) == health, "health lost while standing"
    for was, now in zip(before, after):
        assert wind_up(was) == wind_up(now), f"counted while the player stood: {was} to {now}"
        moved = flat_distance(position(was), position(now))
        assert moved < 0.01, f"moved {moved} m while the player stood"
    # None is hurt yet.
    bars = len(driver.select("Nameplate/HealthBar"))
    assert bars == PLACES, f"{bars} health bars over {PLACES} engaged"

    # E targets the one faced; the engaged stand to either side, so the player turns to one first.
    # Strikes then pass a beat each, until one has been answered and a count is near its end.
    face_engaged(driver)
    driver.key("KeyE")
    driver.frames(3)
    assert newtype(driver.get_resource(PLAYER_TARGET)) not in (None, "None"), "E targeted no one"
    check_hit_clips(driver)
    check_thrust(driver)
    lost = 0.0
    for _ in range(25):
        lost += strike(driver)
        if lost > 0 and min(map(beats_left, foes(driver))) <= 2:
            break
    else:
        raise AssertionError(f"25 Strikes, and {lost} health lost")

    # The arc of a blow just landed has gone, leaving those committed to.
    driver.seconds(0.5)
    # One ahead of the count, so an arc is full when the next beat strikes.
    expected = {
        foe["entity"]: (min(wind["count"] + 1, beats(wind)), beats(wind))
        for foe in foes(driver)
        if (wind := wind_up(foe))
    }
    arcs = [row["components"][ORBS] for row in by_name(driver, "WindUpOrbs", [ORBS])]
    shown = {arc["actor"]: (len(arc["lit_at"]), arc["beats"]) for arc in arcs}
    assert shown == expected, f"orbs lit, of how many: {shown}, not {expected}"
    driver.screenshot("orbs")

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
    assert player_health(driver) == HARDY, f"hit out of reach: {player_health(driver)} health"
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
    assert player_health(driver) < HARDY, "the held blow landed without harm"


def strike_until_due(driver):
    """Strikes until some blow is due on the next beat, and none on the one after."""
    for _ in range(30):
        wait_foes_still(driver)
        if (due := due_in(driver, 1)) and not due_in(driver, 2):
            return due
        strike(driver)
    raise AssertionError(f"no blow due in 30 Strikes: {foes(driver)}")


def use_defense(driver, key):
    """Heals everyone, uses the skill on `key`, and returns the health lost and the beats passed as
    it played out."""
    heal_all(driver)
    beat = clock(driver)["beat"]
    use_slot(driver, key)
    wait_played_out(driver)
    return HARDY - player_health(driver), clock(driver)["beat"] - beat


def check_riposte(driver, struck):
    """The foes `struck` have just been guarded against, so the riposte is lit, and its one use hits
    one of them for its 20 and closes it."""
    state = driver.get("BarSlot5", BAR_SLOT)["state"]
    assert state == "Ready", f"the riposte is {state} after a guarded blow"
    marked = [row["components"][MARK]["actor"] for row in by_name(driver, "NameplateMark", [MARK])]
    opened = [foe["entity"] for foe in struck]
    assert sorted(marked) == sorted(opened), f"marked {marked}, where {opened} are open"
    logged = len(driver.combat_log())
    use_slot(driver, "Digit5")
    wait_played_out(driver)
    player =driver.select("Actor")[0]
    dealt = [
        blow
        for blow in driver.combat_events("HealthLost", since=logged)
        if blow["striker"]["entity"] == player
    ]
    assert len(dealt) == 1 and dealt[0]["amount"] == 20.0, f"the riposte dealt {dealt}"
    assert dealt[0]["target"]["entity"] in opened, f"{dealt} struck none of {opened}"
    state = driver.get("BarSlot5", BAR_SLOT)["state"]
    assert state == "NoOccasion", f"the riposte is {state} once used"
    assert not driver.select("Nameplate/NameplateMark"), "still marked open a beat later"


@stage
def check_defenses(driver):
    """A guard takes 70% off the blow it waits for, and a dodge avoids one, then recovers by the
    beat."""
    driver.mode("Edit")
    start_fight(driver)
    face_engaged(driver)
    driver.key("KeyE")
    driver.frames(3)

    due = strike_until_due(driver)
    whole = sum(damage(wind_up(foe)) for foe in due)
    idle = driver.get("Actor", IDLE)
    assert idle.startswith("CombatStance"), f"the player idles in {idle}, not on guard"
    # Once the last strike's clip has played out.
    driver.expect("Actor/HumanoidArmature", ANIMATION_STATE, idle)
    stood = [how_he_stands(driver, foe) for foe in foes(driver) if engaged(foe)]
    logged = len(driver.combat_log())
    lost, passed = use_defense(driver, "Digit4")
    stood += [how_he_stands(driver, foe) for foe in foes(driver) if engaged(foe)]
    # The answer starts with the blow and outlasts the guard, so it is playing still.
    clip = driver.get("Actor", PLAY_CLIP)["clip"]
    assert clip in ("Parry", "Block"), f"the blow was answered with {clip}"
    assert passed == 1, f"the guard held {passed} beats, not to the blow: {stood}"
    assert abs(lost - 0.3 * whole) < 0.01, f"lost {lost} of {whole}, guarded"
    # The log tells the same: who struck, and what the guard took off.
    blows = driver.combat_events("HealthLost", since=logged)
    strikers = sorted(blow["striker"]["entity"] for blow in blows)
    assert strikers == sorted(foe["entity"] for foe in due), f"logged {blows}, where {due} struck"
    for blow in blows:
        softened = blow["softened"]
        assert [by["status"] for by in softened] == ["Guarding"], f"logged {blow}"
        assert abs(softened[0]["took"] - 0.7 * blow["amount"]) < 0.01, f"logged {blow}"
    # As the swing connects.
    driver.seconds(0.3)
    driver.screenshot("parry")
    check_riposte(driver, due)

    due = strike_until_due(driver)
    lost, passed = use_defense(driver, "Digit3")
    clip = driver.get("Actor", PLAY_CLIP)["clip"]
    dodges = ("DodgeJump", "CrouchIdle", "SidestepLeft", "SidestepRight")
    assert clip in dodges, f"the blow was answered with {clip}"
    assert (lost, passed) == (0.0, 1), f"lost {lost} over {passed} beats, dodging {due}"
    driver.seconds(0.3)
    driver.screenshot("dodge")
    # Still recovering, it does nothing, and a beat passed brings it a beat nearer.
    beat = clock(driver)["beat"]
    driver.key("Digit3")
    driver.frames(3)
    assert clock(driver)["action_left"] == 0.0, "dodged again at once"
    assert clock(driver)["beat"] == beat, "a dodge refused passed a beat"
    before = driver.get_resource(PLAYER_SKILLS)["cooldowns"][0]["beats_left"]
    strike(driver)
    after = driver.get_resource(PLAYER_SKILLS)["cooldowns"][0]["beats_left"]
    assert (before, after) == (4, 3), f"{before} beats to recover, then {after}"
    # Once the sweep has moved.
    driver.seconds(0.5)
    driver.screenshot("recovering")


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
        # Healed as it goes, since the engaged keep up with a walk backward, and strike.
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


def off_facing(foe, stood):
    """How far off facing the player at `stood` `foe` is, in radians."""
    at, facing = position(foe), foe["components"][MOTION]["facing"]
    heading = math.atan2(stood[0] - at[0], stood[2] - at[2])
    return abs((facing - heading + math.pi) % math.tau - math.pi)


@stage
def check_sidestep(driver):
    """An engaged henchman set down a way round the ring from his stand steps back across to it
    without a stop, facing the player all the way."""
    driver.mode("Edit")
    start_fight(driver)
    face_engaged(driver)
    driver.key("KeyE")
    driver.frames(3)
    turn = math.radians(40)
    seen, stopped = [], None
    for _ in range(12):
        wait_foes_still(driver)
        heal_all(driver)
        stood = player_position(driver)
        target = newtype(driver.get_resource(PLAYER_TARGET))
        held = [foe for foe in foes(driver) if engaged(foe)]
        near = next(foe for foe in held if foe["entity"] != target)
        other = next(foe for foe in held if foe is not near)
        # One swinging, or turning to strike, stays where he is.
        if beats_left(near) <= 2:
            strike(driver)
            continue
        at, away = position(near), position(other)
        x, z = at[0] - stood[0], at[2] - stood[2]
        # The way round that takes him from the other.
        if x * (away[2] - stood[2]) - z * (away[0] - stood[0]) > 0:
            turn = -abs(turn)
        else:
            turn = abs(turn)
        moved = [
            stood[0] + x * math.cos(turn) - z * math.sin(turn),
            at[1],
            stood[2] + x * math.sin(turn) + z * math.cos(turn),
        ]
        motion = near["components"][MOTION]
        facing = math.atan2(stood[0] - moved[0], stood[2] - moved[2])
        motion.update(position=moved, previous=moved, facing=facing, previous_facing=facing)
        driver.call(
            "world.insert_components",
            {"entity": near["entity"], "components": {MOTION: motion}},
        )
        use_slot(driver, "Digit1")
        for _ in range(12):
            rows = by_name(driver, "Actor:Henchman", [MOTION, INTENT, STAND])
            row = next(row for row in rows if row["entity"] == near["entity"])
            intent = row["components"][INTENT]
            if intent["speed"] > 0.0 and intent["travel_heading"] not in (None, "None"):
                if not seen:
                    driver.screenshot("sidestep")
                seen.append(math.degrees(off_facing(row, stood)))
            elif seen:
                stopped = flat_distance(position(row), row["components"][STAND]["point"])
                break
            driver.seconds(0.04)
        wait_played_out(driver)
        if seen:
            break
    assert seen, "no henchman set down off his stand sidestepped to it in 12 beats"
    assert max(seen) < 60, f"sidestepping, he faced {seen}° off the player"
    assert stopped is not None and stopped < 0.5, f"he stopped {stopped} m short of his stand"


@stage
def check_start_over(driver):
    """Dead, the player does not walk. F5 puts the fight back as it began, and in the approach two
    henchmen come up to the player, who stands still, at no cost."""
    player = driver.select("Actor")[0]
    set_health(driver, player, 1.0)
    # Until the loss has drained.
    driver.seconds(3.0)
    driver.screenshot("barely_alive")
    set_health(driver, player, 0.0)
    driver.seconds(3.0)
    driver.screenshot("dead")
    fell = player_position(driver)
    driver.press("KeyW")
    driver.seconds(1.0)
    driver.release("KeyW")
    moved = flat_distance(fell, player_position(driver))
    assert moved < 0.05, f"walked {moved} m, dead"

    driver.key("F5")
    driver.frames(5)
    rows = foes(driver)
    assert player_health(driver) == FULL, f"{player_health(driver)} health after F5"
    for foe in rows:
        assert foe["components"][HEALTH_STATE]["current"] == FULL, f"not healed: {foe}"
        assert THREAT not in foe["components"], f"noticed the player again at once: {foe}"
        assert wind_up(foe) is None, f"still counting: {foe}"
        off = min(flat_distance(position(foe), placed) for placed in PLACED)
        assert off < 0.1, f"{off} m from where he is placed: {foe}"
    # Stepped back from where combat began to just outside their aggro radius, 4 m.
    gap = min(flat_distance(player_position(driver), placed) for placed in PLACED)
    assert 4.4 < gap < 4.9, f"the player {gap} m off, not just clear of the henchmen"
    assert clock(driver)["beat"] == 0, f"{clock(driver)} after F5"
    assert newtype(driver.get_resource(PLAYER_TARGET)) in (None, "None"), "a target after F5"

    # Where the two in front both notice the player, and neither of those behind.
    put_player(driver, [111.0, 0.2, 240.5])
    driver.frames(5)
    stood = player_position(driver)

    def gaps():
        return sorted(reach_gap(driver, foe, stood) for foe in foes(driver) if engaged(foe))

    began = gaps()
    assert len(began) == PLACES, f"{len(began)} engaged, noticing the player as they stand"
    driver.wait(
        lambda: (min(gaps(), default=math.inf) < 1.46, lambda: f"the engaged {gaps()} m off"),
        "an engaged henchman to come up to the player, who stands still",
        {"seconds": 10},
    )
    # The first to arrive holds the other to the clock, wherever he has got to.
    driver.seconds(1.0)
    met = gaps()
    assert len(met) == PLACES and met[1] < began[1] - 0.4, f"the engaged {began} m off, then {met}"
    driver.screenshot("approach")
    found = clock(driver)
    assert (found["beat"], found["elapsed"]) == (0, 0.0), f"the approach cost beats: {found}"
    assert player_health(driver) == FULL, f"{player_health(driver)} health after the approach"


def trial_foes(driver):
    return by_name(driver, "Actor:", [MOTION, HEALTH_STATE, THREAT, ENGAGED], with_=[TRIAL_FOE])


def wait_trial_foes(driver, count):
    """Waits for the trial to have `count` foes, all living, and returns them."""

    def check():
        health = [foe["components"].get(HEALTH_STATE) for foe in trial_foes(driver)]
        living = [found for found in health if found and found["current"] > 0.0]
        return len(health) == len(living) == count, lambda: f"{health}"

    driver.wait(check, f"{count} living foes in the ring", WAIT)
    return trial_foes(driver)


def ask_master(driver):
    """Stands the player before the master of ceremonies, facing him, and talks to him."""
    motion = driver.get("Actor", MOTION)
    driver.set("Actor", MOTION, motion | {"facing": 0.0})
    put_player(driver, BEFORE_MASTER)

    def offered():
        caption = driver.get("InteractionPromptCaption", TEXT)
        return caption == "Talk", lambda: f"{caption!r}"

    driver.wait(offered, "the prompt to offer Talk")
    driver.key("KeyE")
    driver.present("Conversation")


def choose(driver, option):
    """Chooses an option once it takes input, and waits for the conversation to end."""
    driver.present(option)

    def enabled():
        found = driver.call(
            "world.get_components",
            {
                "entity": driver.select(option)[0],
                "components": [INTERACTION_DISABLED],
                "strict": False,
            },
        )
        return INTERACTION_DISABLED not in found["components"], "disabled"

    driver.wait(enabled, f"{option} to take input")
    driver.click(option)
    driver.absent("Conversation", {"seconds": 10})


@stage
def check_arena(driver):
    """A trial of two, begun by name, is fought in the ring, and the next, begun in conversation,
    clears it."""
    driver.mode("Edit")
    driver.goto(BEFORE_MASTER, 12.0, azimuth=0.0)
    put_player(driver, BEFORE_MASTER)
    driver.mode("Play")
    heal_all(driver)
    driver.present(MASTER, timeout=WAIT)
    driver.run_action(driver.select(MASTER)[0],"package::trials::playground::two_henchmen")
    pair = {foe["entity"] for foe in wait_trial_foes(driver, 2)}
    assert not newtype(driver.get_resource(COMBAT_MODE)), "in combat outside the ring"

    # While it is on, he sends the player to the ring and offers nothing.
    ask_master(driver)
    driver.absent("Conversation", {"seconds": 10})
    assert {foe["entity"] for foe in trial_foes(driver)} == pair, "another trial began"

    put_player(driver, RINGSIDE)
    driver.screenshot("trial")

    def fighting():
        noticed = [THREAT in foe["components"] for foe in trial_foes(driver)]
        return newtype(driver.get_resource(COMBAT_MODE)), lambda: f"threat {noticed}"

    walk_until(driver, fighting, "combat to start in the ring")
    for foe in pair:
        set_health(driver, foe, 0.0)

    def over():
        return not newtype(driver.get_resource(COMBAT_MODE)), "in combat"

    driver.wait(over, "combat to end with the foes dead", {"seconds": 5})
    assert {foe["entity"] for foe in trial_foes(driver)} == pair, "the bodies did not stay"

    ask_master(driver)
    choose(driver, "Option0")
    # One, so the bodies have gone.
    wait_trial_foes(driver, 1)


def character_aspect(characters, label, name):
    """The aspect `name` of the character `label`, its own or the nearest it inherits, or `None`."""
    while label is not None:
        entry = characters[label]
        if name in entry.get("aspects", {}):
            return entry["aspects"][name]
        # All in one file.
        label = entry["extends"].removeprefix("#") if "extends" in entry else None
    return None


def check_armatures_listed():
    """Every armature that some character with combat moves has is in `ARMATURES`."""
    characters = json.loads((ASSETS / CHARACTERS).read_text())
    found = {}
    for label, entry in characters.items():
        moves = character_aspect(characters, label, "CombatMoves")
        if entry.get("abstract") or not moves or not moves.get("moves"):
            continue
        armature = character_aspect(characters, label, "Armature") or {}
        skin = character_aspect(characters, label, "Skin")
        found.setdefault(armature.get("clips", skin.partition("#")[0]), label)
    missing = {clips: label for clips, label in found.items() if clips not in ARMATURES}
    assert not missing, f"armatures with combat moves but no test fight, and who has them: {missing}"
