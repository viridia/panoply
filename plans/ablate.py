"""Performance ablation: where does frame time go?

    bevy-remote-driver plans/ablate.py

At one spot, at camera distance DIST (default 20), with vsync off, measures the frame time with
everything on, then with one thing switched off at a time over BRP: leaves, bark, water, outlines,
flora, ground, ground under water, actors, three quarters of the pixels (viewport inset), SSAO,
SMAA, flora's shadows (`NotShadowCaster`), flora's CPU culling (`NoCpuCulling`), portals, and
all rendering (camera inactive). A large drop names the cost; no drop
rules it out. Also prints the render passes' CPU times, their GPU times and shader invocations
where the backend records them (Vulkan and DX12), and the entity count. The window must stay in
front for the whole run.

    ABLATE=ssao,smaa bevy-remote-driver plans/ablate.py

runs only the experiments whose names contain one of the given words, so `ABLATE=none` runs none
and stops after the baseline's report. `ABLATE=model` hides each flora model loaded, in turn, and
`ABLATE=hemlock,poplar` those models only; a run without `ABLATE` leaves these out.

    AT=townsfolk bevy-remote-driver plans/ablate.py

measures at another spot: `forest` (the default), `trees`, `ocean` (open water), `portal` (the
mine entrance with its far end in view) or `townsfolk`. At the last spot of a run, two experiments
that cannot be undone follow, each measured on top of the one before: actors' animation off, then
actors despawned.

    AT=forest,trees,ocean,portal,townsfolk bevy-remote-driver plans/ablate.py

measures each spot in turn in one launch, and ends with a table of what each experiment saves at
each spot, in frame time and, where the backend records it, GPU time: the cost survey, about 40
minutes on `Aerdra`.
"""

import math
import os
import time

from _panoply_driver import PanoplyDriver

BIN = "panoply"
DRIVER = PanoplyDriver
# A measurement, not a check: a directory run leaves it out.
TAGS = ["manual"]
WINDOW = "bevy_window::window::Window"
VISIBILITY = "bevy_camera::visibility::Visibility"
SETTLE = 60
# Camera distance to measure at; the game's normal distance is about 20. DIST=40 overrides.
DISTANCE = float(os.environ.get("DIST", "20"))
# Forest, shoreline, water, grass and rocks in view at distance 20: a representative, near
# worst-case spot. (At distance 20, (80, 80) frames only water.)
# Townsfolk: where `plans/actors.py` views them, from their front at 45°.
# Portal: the mine entrance `playground.mine.1` from its open side, as `plans/portals.py` sees it,
# at the game's camera distance unless DIST is set.
LOCATIONS = {
    "forest": ("playground", [110.0, 0.0, 150.0], None),
    "townsfolk": ("playground", [145.0, 0.0, 6.0], -0.75 * math.pi),
    # Only trees, terrain and a little water, facing north-west (+x, +z).
    "trees": ("playground", [47.0, 0.0, 78.0], 0.25 * math.pi),
    "portal": ("playground", [67.5, 0.0, 163.0], 1.5 * math.pi, 11.0),
    # Open water, as `plans/lighting.py` sees it: water is most of the view.
    "ocean": ("playground", [189.0, 0.0, 62.0], None),
}
SPOTS = [spot for spot in os.environ.get("AT", "forest").split(",") if spot]
# Flora's node names, in the models' glTF files.
LEAF_NODES = ["leaf", "leaves"]
BARK_NODES = ["bark"]
# Flora's models, as `terrain.biomes.json` names them after the `#`.
FLORA_MODELS = [
    "buckberry", "dead1", "dead2", "dead3", "dead4", "desert1", "dreamsage", "eldenthorn",
    "fireweed", "hemlock1", "hemlock2", "hemlock3", "hemlock4", "leechgrass", "pine-arctic1",
    "pine-arctic2", "pine-arctic3", "pine-drooping", "pine-fluffy", "poplar-green",
    "poplar-green2", "poplar-green3", "poplar-ivory", "poplar-orange", "poplar-yellow", "rimeslip",
    "scragbush", "scrubthistle", "sticklebrush", "whitespear", "wracknettle",
]
HOME = "panoply_actors::precinct_actors::HomePrecinct"
SKINNED_MESH = "bevy_mesh::skinning::SkinnedMesh"
ANIMATION_GRAPH = "bevy_animation::graph::AnimationGraphHandle"


def mutate(driver, entity, component, path, value):
    driver.call(
        "world.mutate_components",
        {"entity": entity, "component": component, "path": path, "value": value},
    )


def frame_time(driver, seconds=1.5):
    """Average milliseconds per frame over `seconds`, after letting a change settle.

    The driver's diagnostics report the latest single frame, which is too noisy to compare, so
    this counts frames over wall time instead, without polling the app in between.
    """
    driver.frames(SETTLE)
    f0, t0 = driver.frame(), time.monotonic()
    time.sleep(seconds)
    f1, t1 = driver.frame(), time.monotonic()
    return (t1 - t0) * 1000 / max(1, f1 - f0)


def render_diagnostics(driver, samples=30):
    """Each `render/` diagnostic averaged over `samples` readings, since a reading is the latest
    frame's."""
    readings = {}
    for _ in range(samples):
        driver.frames(4)
        for diagnostic in driver.call("diagnostics.get", {})["diagnostics"]:
            path, value = diagnostic["path"], diagnostic["value"]
            if path.startswith("render/") and value is not None:
                readings.setdefault(path, []).append(value)
    return {path: sum(values) / len(values) for path, values in readings.items()}


def window_pixels(driver):
    window = driver.call(
        "world.get_components", {"entity": driver.window, "components": [WINDOW]}
    )["components"][WINDOW]["resolution"]
    return window["physical_width"] * window["physical_height"]


def gpu_summary(driver):
    """The GPU time over every pass, and the main opaque pass's time and shading, for one
    experiment's line: the total (None where the backend does not record it) and the text."""
    average = render_diagnostics(driver)
    total = sum(v for k, v in average.items() if k.endswith("/elapsed_gpu"))
    name = "render/main_opaque_pass_3d"
    ms = average.get(f"{name}/elapsed_gpu")
    if ms is None:
        return None, ""
    fragments = average.get(f"{name}/fragment_shader_invocations", 0.0)
    vertices = average.get(f"{name}/vertex_shader_invocations", 0.0)
    pixels = window_pixels(driver)
    text = (
        f"; GPU {total:.2f} ms, opaque pass {ms:.2f} ms, {fragments / pixels:.2f} fragments/pixel,"
        f" {vertices:,.0f} vertices"
    )
    return total, text


def gpu_report(driver):
    """Prints each render pass's GPU time and shader invocations. Bevy records these on Vulkan and
    DX12 only, so on Metal this says so and prints nothing else."""
    average = render_diagnostics(driver)
    passes = sorted(
        (
            (path.removesuffix("/elapsed_gpu"), value)
            for path, value in average.items()
            if path.endswith("/elapsed_gpu")
        ),
        key=lambda row: -row[1],
    )
    if not passes:
        print("GPU: no timestamps on this backend")
        return
    pixels = window_pixels(driver)
    print(f"GPU, ms per frame:{sum(ms for _, ms in passes):.2f} in all; window {pixels} pixels")
    for name, ms in passes:
        fragments = average.get(f"{name}/fragment_shader_invocations")
        vertices = average.get(f"{name}/vertex_shader_invocations")
        counts = ""
        if fragments is not None:
            counts += f"  {fragments / pixels:.2f} fragments per pixel"
        if vertices is not None:
            counts += f"  {vertices:,.0f} vertices"
        print(f"  {name}: {ms:.2f} ms{counts}")


def set_visible(driver, name, visible):
    for entity in driver.select(name):
        mutate(driver, entity, VISIBILITY, "", "Inherited" if visible else "Hidden")


def with_component(driver, component):
    rows = driver.call("world.query", {"data": {"components": []}, "filter": {"with": [component]}})
    return [row["entity"] for row in rows]


def set_actors_visible(driver, visible):
    """The precincts' actors: their bodies, outlines and features, in every pass."""
    for entity in with_component(driver, HOME):
        mutate(driver, entity, VISIBILITY, "", "Inherited" if visible else "Hidden")


def stop_animation(driver):
    """Without a graph, Bevy skips a skeleton's bones: no clips sampled, no bones moved."""
    for entity in with_component(driver, ANIMATION_GRAPH):
        driver.call("world.remove_components", {"entity": entity, "components": [ANIMATION_GRAPH]})


def despawn_actors(driver):
    for entity in with_component(driver, HOME):
        driver.call("world.despawn_entity", {"entity": entity})


CAMERA = "bevy_camera::camera::Camera"


INSET = "panoply_core::viewport::ViewportInset"


def set_inset(driver, fraction):
    """Insets the 3D view by `fraction` of the window's logical size, from the right and bottom."""
    window = driver.call(
        "world.get_components", {"entity": driver.window, "components": [WINDOW]}
    )["components"][WINDOW]["resolution"]
    scale = window.get("scale_factor", 2.0)
    width = window["physical_width"] / scale
    height = window["physical_height"] / scale
    driver.call(
        "world.mutate_resources",
        {"resource": INSET, "path": "", "value": {
            "left": 0.0, "top": 0.0, "right": width * fraction, "bottom": height * fraction,
        }},
    )


def insert(driver, entity, components):
    driver.call("world.insert_components", {"entity": entity, "components": components})


SSAO = "bevy_pbr::ssao::ScreenSpaceAmbientOcclusion"
# What SSAO requires, and nothing else in Panoply uses.
PREPASSES = ["bevy_core_pipeline::prepass::DepthPrepass", "bevy_core_pipeline::prepass::NormalPrepass"]
SMAA = "bevy_anti_alias::smaa::Smaa"
CHILD_OF = "bevy_ecs::hierarchy::ChildOf"
FLORA_MARKERS = "panoply.flora_markers"


removed = {}


def remove_from_camera(driver, component, also=()):
    """Removes `component` from the camera, with `also`, keeping its value for `restore`, which
    puts back `main.rs`'s settings."""
    camera = driver.camera()
    removed[component] = driver.call(
        "world.get_components", {"entity": camera, "components": [component]}
    )["components"][component]
    driver.call("world.remove_components", {"entity": camera, "components": [component, *also]})


def restore(driver, component):
    """Puts back what `remove_from_camera` removed; a component's requirements come with it."""
    insert(driver, driver.camera(), {component: removed.pop(component)})


def parent(driver, entity):
    return driver.call("world.get_components", {"entity": entity, "components": [CHILD_OF]})[
        "components"
    ][CHILD_OF]


hidden_ground = []


def hide_ground_under_water(driver):
    """Hides the ground of every parcel that has water: at open water, the ground the water is
    blended over; on a shore, the dry ground beside it as well."""
    wet = {parent(driver, entity) for entity in driver.select("Water")}
    for entity in driver.select("Ground"):
        if parent(driver, entity) in wet:
            mutate(driver, entity, VISIBILITY, "", "Hidden")
            hidden_ground.append(entity)
    print(f"  ground hidden in {len(hidden_ground)} parcels with water")


def show_ground_under_water(driver):
    for entity in hidden_ground:
        mutate(driver, entity, VISIBILITY, "", "Inherited")
    hidden_ground.clear()


def flora_marker(driver, marker, on):
    """Gives every flora mesh `marker` (`no_cpu_culling` or `not_shadow_caster`), or takes it
    back, through `panoply.flora_markers`. Bevy panics ("Binning main entity ... when it was
    already binned") when `NoCpuCulling` comes or goes on a mesh being drawn, so flora is hidden
    for a few frames around the change, to leave its bins first."""
    hide = marker == "no_cpu_culling"
    if hide:
        set_visible(driver, "Flora", False)
        driver.frames(3)
    count = driver.call(FLORA_MARKERS, {"marker": marker, "on": on})
    if hide:
        driver.frames(3)
        set_visible(driver, "Flora", True)
    if on:
        print(f"  {marker} on {count} flora meshes")


def set_camera_active(driver, active):
    mutate(driver, driver.camera(), CAMERA, ".is_active", active)


def camera_off(driver):
    """The main camera inactive, and the portal views ended first: turning the camera back on with a
    portal in view panics Bevy's light preparation (X169)."""
    end_portal_views(driver)
    set_camera_active(driver, False)


def camera_on(driver):
    set_camera_active(driver, True)
    driver.frames(SETTLE)
    restore_portal_views(driver)


PORTAL_TARGET = "panoply_portals::portal_aspect::PortalTarget"
portal_targets = {}


def end_portal_views(driver):
    """Empties every portal target's realm, which ends their views. Switching a portal camera's
    `is_active` instead panics Bevy's light preparation when it comes back on: the cascades for it
    are built before the change."""
    rows = driver.call(
        "world.query", {"data": {"components": [PORTAL_TARGET]}, "filter": {"with": [PORTAL_TARGET]}}
    )
    for row in rows:
        realm = row["components"][PORTAL_TARGET]["realm"]
        portal_targets[row["entity"]] = realm
        mutate(driver, row["entity"], PORTAL_TARGET, ".realm", "")


def restore_portal_views(driver):
    for entity, realm in portal_targets.items():
        mutate(driver, entity, PORTAL_TARGET, ".realm", realm)
    portal_targets.clear()


def run(driver):
    driver.present("PrimaryCamera")
    mutate(driver, driver.window, WINDOW, ".present_mode", "AutoNoVsync")
    driver.frames(30)
    driver.screenshot("focus")
    print(f"window: {window_pixels(driver)} pixels")
    # Each spot's base frame and GPU times, then each experiment's savings: (frame, GPU) by spot.
    bases = {}
    savings = {}
    for index, spot in enumerate(SPOTS):
        print(f"\n== {spot}")
        last = index == len(SPOTS) - 1
        bases[spot] = measure_spot(driver, spot, last, savings)
    print_table(bases, savings)
    driver.exits("Escape")


def measure_spot(driver, spot, last, savings):
    """Measures every experiment at `spot`, adding each one's savings to `savings`, and returns
    the spot's base frame and GPU times. The experiments that cannot be undone run only at the
    `last` spot."""
    location = LOCATIONS[spot]
    realm, position, azimuth = location[:3]
    distance = location[3] if len(location) > 3 and "DIST" not in os.environ else DISTANCE
    driver.goto(position, distance, azimuth, realm=realm)
    base = frame_time(driver)
    print(f"camera distance {distance}")
    driver.screenshot(f"location_{spot}")

    diagnostics = {
        d["path"]: d["value"]
        for d in driver.call("diagnostics.get", {})["diagnostics"]
        if d["value"] is not None
    }
    print(f"entities: {diagnostics.get('entity_count', 0):.0f}")
    print(f"outlines: {len(driver.select('Outline'))}")
    print(f"precinct actors: {len(with_component(driver, HOME))}")
    print(f"skinned meshes: {len(with_component(driver, SKINNED_MESH))}")
    passes = sorted(
        ((k, v) for k, v in diagnostics.items() if k.startswith("render/") and k.endswith("elapsed_cpu")),
        key=lambda kv: -kv[1],
    )
    for key, value in passes[:12]:
        print(f"  {key}: {value:.2f} ms")
    print(f"baseline: {base:.1f} ms")
    gpu_report(driver)
    base_gpu, _ = gpu_summary(driver)

    def hide_all(names):
        for name in names:
            set_visible(driver, name, False)

    def show_all(names):
        for name in names:
            set_visible(driver, name, True)

    experiments = [
        # The models' own node names: every tree and shrub is opaque bark and alpha-masked leaves.
        ("leaves hidden", lambda: hide_all(LEAF_NODES), lambda: show_all(LEAF_NODES)),
        ("bark hidden", lambda: hide_all(BARK_NODES), lambda: show_all(BARK_NODES)),
        # Switching shadow_maps_enabled off at runtime panics bevy_pbr 0.20's render thread
        # ("Failed to get directional light visible entities for cascade"), so there is no
        # shadows experiment; flora's shadows are taken away by `NotShadowCaster` below.
        ("water hidden", lambda: set_visible(driver, "Water", False), lambda: set_visible(driver, "Water", True)),
        ("outlines hidden", lambda: set_visible(driver, "Outline", False), lambda: set_visible(driver, "Outline", True)),
        ("flora hidden", lambda: set_visible(driver, "Flora", False), lambda: set_visible(driver, "Flora", True)),
        ("ground hidden", lambda: set_visible(driver, "Ground", False), lambda: set_visible(driver, "Ground", True)),
        ("ground under water hidden", lambda: hide_ground_under_water(driver), lambda: show_ground_under_water(driver)),
        ("actors hidden", lambda: set_actors_visible(driver, False), lambda: set_actors_visible(driver, True)),
        # A quarter of the pixels: the 3D view shrunk to half width and half height by the
        # editor's viewport inset. (Resizing the window over BRP sets width and height on
        # separate frames, which wgpu rejects; the scale-factor override has no effect.)
        ("quarter pixels", lambda: set_inset(driver, 0.5), lambda: set_inset(driver, 0.0)),
        # Per-pixel costs, switched on the camera: SSAO with the prepasses it requires.
        ("ssao off", lambda: remove_from_camera(driver, SSAO, PREPASSES), lambda: restore(driver, SSAO)),
        ("smaa off", lambda: remove_from_camera(driver, SMAA), lambda: restore(driver, SMAA)),
        # The bound on cheaper flora shadows: none at all.
        ("flora casts no shadow", lambda: flora_marker(driver, "not_shadow_caster", True), lambda: flora_marker(driver, "not_shadow_caster", False)),
        # Flora out of Bevy's CPU visibility passes, culled on the GPU instead.
        ("flora not culled on CPU", lambda: flora_marker(driver, "no_cpu_culling", True), lambda: flora_marker(driver, "no_cpu_culling", False)),
        # A portal's cost, where one is in view (AT=portal). Emptying a portal camera's render
        # layers instead, to keep all but its drawing, panics Bevy's light preparation when they
        # come back (`light.rs`: no cascades yet for that view).
        ("portal views ended", lambda: end_portal_views(driver), lambda: restore_portal_views(driver)),
        # Nothing rendered at all: what remains is the main world's own systems.
        ("camera inactive", lambda: camera_off(driver), lambda: camera_on(driver)),
    ]
    # Screenshots of what an experiment should leave looking the same, or as intended.
    shots = {"quarter pixels", "flora casts no shadow", "flora not culled on CPU"}
    # ABLATE=ssao,smaa runs only experiments whose names contain one of the words.
    only = [w for w in os.environ.get("ABLATE", "").split(",") if w]
    if only:
        # One experiment per flora model, only when asked for, since each costs seconds. A model
        # hidden is hidden everywhere it is loaded, whether or not it is in view.
        for model in FLORA_MODELS:
            count = len(driver.select(model))
            if count and any(w in f"model {model}" for w in only):
                experiments.append(
                    (
                        f"model {model} ({count} loaded)",
                        lambda model=model: set_visible(driver, model, False),
                        lambda model=model: set_visible(driver, model, True),
                    )
                )
        experiments = [e for e in experiments if any(w in e[0] for w in only)]
    again = base
    for name, apply, undo in experiments:
        apply()
        t = frame_time(driver)
        gpu, text = gpu_summary(driver)
        if name == "camera inactive":
            # Nothing is rendered, so the diagnostics hold the last frame drawn.
            gpu, text = None, ""
        if name in shots:
            driver.screenshot(f"{spot}_{name.replace(' ', '_')}")
        undo()
        again = frame_time(driver)
        # Against the GPU time once restored, as the frame time is: within a spot it drifts up by
        # about 1 ms from the baseline's reading, with nothing changed (`Aerdra`).
        restored_gpu = gpu_summary(driver)[0] if gpu is not None else None
        print(f"{name}: {t:.1f} ms (saves {again - t:+.1f} ms; restored {again:.1f} ms){text}")
        gpu_saved = restored_gpu - gpu if restored_gpu is not None else None
        savings.setdefault(name, {})[spot] = (again - t, gpu_saved)

    # Not undone, so they run last, each on top of the one before. Restoring animation or actors
    # would mean rebuilding them.
    permanent = [
        ("animation off", lambda: stop_animation(driver)),
        ("actors despawned", lambda: despawn_actors(driver)),
    ]
    if only:
        permanent = [p for p in permanent if any(w in p[0] for w in only)]
    if not last:
        permanent = []
    reference = again
    for name, apply in permanent:
        apply()
        t = frame_time(driver)
        print(f"{name}: {t:.1f} ms (saves {reference - t:+.1f} ms)")
        savings.setdefault(name, {})[spot] = (reference - t, None)
        reference = t
    return base, base_gpu


def print_table(bases, savings):
    """What each experiment saves at each spot, in ms of frame time, with GPU time after a slash
    where the backend records it: a Markdown table for `docs/notes.md`."""
    spots = list(bases)

    def cell(value):
        frame, gpu = value
        return f"{frame:+.1f}" if gpu is None else f"{frame:+.1f} / {gpu:+.1f}"

    print("\n| Experiment | " + " | ".join(spots) + " |")
    print("| --- |" + " ---: |" * len(spots))
    base_cells = [cell(bases[spot]).lstrip("+") for spot in spots]
    print("| baseline | " + " | ".join(base_cells) + " |")
    for name, by_spot in savings.items():
        cells = [cell(by_spot[spot]) if spot in by_spot else "" for spot in spots]
        print(f"| {name} | " + " | ".join(cells) + " |")
