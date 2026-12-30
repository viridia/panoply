"""Each species' combat: a trial of three against each armature that has combat moves, but the
henchmen's, whom `combat.py` fights.

    bevy-remote-driver plans/species.py

A stage apiece, from `ARMATURES` in `combat.py`, run alone as `plans -t kreekin`. They come up to the
player, who stands still; each of their moves lands; one is struck, and dies. Checked by eye in
`reshari.png` and so on: two or three of them before the player, on guard, weapons in hand if they
have any.

It says nothing of how hard a fight is: everyone is healed before each Strike, so that the fight
lasts until every move has landed, and then the foes' health is set to end it.
"""

import json
import math

from _editor import NAME
from _panoply_driver import PanoplyDriver, PanoplyStages
from combat import (
    ANIMATION_STATE,
    ARMATURES,
    ASSETS,
    BEFORE_MASTER,
    CHARACTERS,
    COMBAT_MODE,
    FULL,
    HARDY,
    MASTER,
    PLAYER_TARGET,
    RINGSIDE,
    THREAT,
    WAIT,
    character_aspect,
    engaged,
    face_engaged,
    heal_all,
    newtype,
    player_position,
    put_player,
    reach_gap,
    set_health,
    trial_foes,
    use_slot,
    wait_foes_still,
    wait_played_out,
    wait_trial_foes,
    walk_until,
)

BIN = "panoply"
DRIVER = PanoplyDriver
# Slow, and only a change to a species or to combat's code can break it, so it runs when named.
TAGS = ["manual"]
CHILD_OF = "bevy_ecs::hierarchy::ChildOf"

stage = PanoplyStages()


def run(driver):
    driver.present("PrimaryCamera")
    driver.present("Actor/ActorBody", timeout=WAIT)
    with driver.combat_logged():
        stage.run(driver)
    # In play, Escape lets go of the target, or opens the system menu.
    driver.mode("Edit")
    driver.exits("Escape")


def moves_of(name):
    """The names of the moves that the actor named `name` ever uses, from its exemplar."""
    characters = json.loads((ASSETS / CHARACTERS).read_text())
    moves = character_aspect(characters, name.removeprefix("Actor:"), "CombatMoves")["moves"]
    names = set()
    for move in moves:
        file, _, label = move["skill"].partition("#")
        if move.get("weight", 1) > 0:
            names.add(json.loads((ASSETS / file).read_text())[label]["name"])
    return names


def skeleton_states(driver, actor, selector):
    """What each skeleton that `selector` matches plays, of those under `actor`: actors placed
    elsewhere in the playground share the ring's foes' names."""

    def components(entity, *names):
        asked = {"entity": entity, "components": list(names), "strict": False}
        return driver.call("world.get_components", asked)["components"]

    states = []
    for skeleton in driver.select(selector):
        above = skeleton
        while above is not None and above != actor:
            above = components(above, CHILD_OF).get(CHILD_OF)
        if above == actor:
            states.append(components(skeleton, ANIMATION_STATE).get(ANIMATION_STATE))
    return states


def check_armature(driver, species):
    """Three foes of one armature come up to the player, land each of their moves, are struck, and
    die."""
    driver.mode("Edit")
    driver.goto(BEFORE_MASTER, 12.0, azimuth=0.0)
    put_player(driver, BEFORE_MASTER)
    driver.mode("Play")
    heal_all(driver)
    driver.present(MASTER, timeout=WAIT)
    action = f"package::trials::playground::three_{species}"
    driver.run_action(driver.select(MASTER)[0], action)
    ring = {foe["entity"]: foe["components"][NAME] for foe in wait_trial_foes(driver, 3)}
    put_player(driver, RINGSIDE)

    def noticed():
        threat = [THREAT in foe["components"] for foe in trial_foes(driver)]
        return all(threat), lambda: f"threat {threat}"

    walk_until(driver, noticed, "all three to notice the player")
    stood = player_position(driver)

    def closed():
        gaps = [reach_gap(driver, foe, stood) for foe in trial_foes(driver) if engaged(foe)]
        return min(gaps, default=math.inf) < 1.4, lambda: f"the engaged {gaps} m off"

    driver.wait(closed, "a foe to come up to the player, who stands still", {"seconds": 10})
    driver.seconds(1.0)
    driver.screenshot(species)

    def heal():
        set_health(driver, driver.select("Actor")[0], HARDY)
        for foe in ring:
            set_health(driver, foe, FULL)

    face_engaged(driver, trial_foes(driver))
    driver.key("KeyE")
    driver.frames(3)
    target = newtype(driver.get_resource(PLAYER_TARGET))
    assert target in ring, f"E targeted {target}, none of {ring}"

    logged = len(driver.combat_log())
    wanted = set().union(*map(moves_of, ring.values()))
    landed = set()
    for _ in range(40):
        wait_foes_still(driver)
        heal()
        use_slot(driver, "Digit1")
        wait_played_out(driver)
        used = driver.combat_events("SkillUsed", since=logged)
        landed = {use["skill"] for use in used if use["user"]["entity"] in ring}
        if landed == wanted:
            break
    assert landed == wanted, f"in 40 Strikes, {landed} landed of {wanted}"
    blows = driver.combat_events("HealthLost", since=logged)
    assert any(blow["target"]["entity"] == target for blow in blows), f"{target} was never struck"
    hurt = [blow for blow in blows if blow["striker"] and blow["striker"]["entity"] in ring]
    assert hurt and all(blow["amount"] > 0 for blow in hurt), f"blows that did no harm: {hurt}"

    # One is felled by a Strike, and the rest go with it.
    wait_foes_still(driver)
    heal()
    set_health(driver, target, 1.0)
    use_slot(driver, "Digit1")
    for foe in ring:
        if foe != target:
            set_health(driver, foe, 0.0)

    def lies_dead():
        states = skeleton_states(driver, target, f"{ring[target]}/Armature")
        return states == ["Dead"], lambda: f"{states}"

    driver.wait(lies_dead, f"{ring[target]} to fall and lie dead", {"seconds": 5})

    def over():
        return not newtype(driver.get_resource(COMBAT_MODE)), "in combat"

    driver.wait(over, "combat to end with the foes dead", {"seconds": 5})


def add_armature_stage(species):
    def check(driver):
        check_armature(driver, species)

    check.__name__ = f"check_{species}"
    stage("combat")(check)


for fought in filter(None, ARMATURES.values()):
    add_armature_stage(fought)
