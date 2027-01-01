# Agent instructions

Panoply is a semi-procedural RPG on Bevy main.

## Orient

1. Read `docs/roadmap.md`: the chunks to come, in order. `docs/goals.md` says what the game is
   for.
2. Check `git log --oneline -5`.
3. Read `docs/issues.md`: findings not yet routed.

The other ledgers, read by entry when cited: `docs/decisions.md` (`D<n>`, why things are as they
are), `docs/deferred.md` (`X<n>`, work put off, each with its gate), `docs/later.md` (`X<n>` too,
work for a more complete game, with no gate), `docs/actor-requirements.md` (`R<n>`), `docs/notes.md`
(measurements, Bevy's observed behaviour, recipes) and `docs/changelog.md` (what has landed);
`docs/art.md` holds the author's own tasks, kept out of issues. Print an entry by its id rather than
reading the file: `scripts/show.py D24 PAN3` (`--toc D` lists one prefix's entries).

The rest of `docs/` are design docs, each owning one subsystem's design and cited by section
(`saga.md`, `modding.md`, `combat.md`), and references, which map something outside Panoply
(`faery.md`, the old engine's code).

## Tools

The scripts in `scripts/` are allowlisted in `.claude/settings.json` by absolute path, so call them
as `/Users/talin/Projects/games/panoply/scripts/<name>`, never through `python3` or a relative path,
which would prompt. A new tool lands with its allow rule in the same chunk: every tool that only
reads or diagnoses gets one, and so does a vetted mechanical rewrite (a formatter).

- `verify.sh`: the verification recipe below, in one call.
- `xref.py`: every cited id resolves, counters are current, changelog entries keep to one line.
- `asset_xref.py`: every path a precinct or exemplar names resolves, known breaks listed against
  their ledger entries.
- `precinct.py`: reads precinct files, in place of a throwaway script: a precinct's sections or one
  instance (`show`), the instances using an exemplar, label or aspect (`find`), and, after anything
  re-saves a precinct, what changed against git (`diff`).
- `msgpack_dump.py`: prints any MessagePack asset as JSON (terrain contours and maps, precincts), in
  place of a throwaway decoder: one key path (`--select`), byte strings whole (`--bytes`).
- `show.py`: prints ledger entries by id.
- `find.py "<description>"`: the ledger entries and doc passages closest in meaning to a description
  in any words, through a local Ollama embedding model, for when the id, the file and the words are
  forgotten. Each machine pulls the model once (`ollama pull qwen3-embedding:0.6b`).
- `chunk_deps.py docs/deps.html`: draws the roadmap's `*Needs:*` as a page of the dependency graph,
  its longest chains and the chunks that can start now.
- `outlines.py`: lists the meshes in `assets/` drawn without an outline, and whether faery outlined
  them (`--none` for those nothing outlines).
- `blend_inventory.py`: what is wrong with `.blend` files' clips, materials and export settings
  (D55). It and the other `blend_*.py` run themselves inside Blender, headless.
- `blend_export.py`: exports `.blend` files with their remembered settings (`--to DIR` elsewhere).
- `blend_cleanup.py`: repairs what the inventory reports; a dry run unless `--apply`, which saves
  `.blend` files, so it has no allow rule.
- `split_bones.py`: cuts bones in two, sharing their weights, and measures that no clip moved
  (PAN281); where the bear's spine and tail would start. A dry run unless `--apply`, which saves
  `.blend` files, so it has no allow rule.
- `glb_compare.py`: what a re-export changed, clip by clip and pose by pose, against git `HEAD`.
- `retarget_quaternius.py`: puts a clip from `artwork/quaternius/` on the humanoid (D197), in a live
  Blender session; its docstring has the calls.
- `walk_right.py`: makes the humanoid's sidestep clip, `WalkRight` (D221), in a live Blender
  session; where another species' would start (PAN161).
- `copy_heads.py`: copies one outfit's head onto others in the same humanoid `.blend` (I134); a
  report unless `--apply`, which saves the `.blend` file, so it has no allow rule.
- `child_meshes.py`: reshapes the adult humanoid's outfits and hair into a child's or a youth's, a
  rough pass to finish by hand; `--renders DIR` pictures them beside the adult. `--apply` saves a
  `.blend` file, so it has no allow rule.
- `beast_clips.py`: makes the canine's leaping bites (D223) and its `WalkRight`, headless or in a
  live Blender session; where the bear's attack would start (PAN160d).
- `serpent_clips.py`: weights the serpent's body to its bones and makes its clips (PAN284), headless
  or in a live Blender session.
- `serpent_skin.py`: paints the serpent's scales in grays for its `Skin` color to tint, and wraps
  them round its body (PAN284); where another scaled skin would start.
- `reshari_clips.py`: makes the reshari's `Manacled` clip, hung by the wrists from a pair of
  `WallManacles` (PAN303a), headless or in a live Blender session.
- `local_sweep.py`: asks a local Ollama model the same questions about each of several files, one
  answer per file, citing lines, for bulk reading whose claims are then checked at the source.
- The asset pipeline, `packages/build-assets/pipeline.ts`, reads `artwork/` and writes `assets/`:
  `npm --prefix /Users/talin/Projects/games/panoply/packages/build-assets run build` (or
  `build:watch`, backgrounded; the game hot-reloads). Run it after `artwork/` or the pipeline
  changes, then `git status` shows which assets it wrote.
- `font_corath.py`: builds the game UI's font, Corath, from the Macondo fonts in
  `artwork/fonts/Macondo/`. It runs through `uv`, which fetches fontTools on first use.
- `lucide_icons.sh <name>…`: fetches Lucide icons and writes them as the editor's 48 px white PNGs
  into `assets/editor/icons/lucide/`. It downloads, so it has no allow rule.
- `sfx_picker.py [FOLDER...]`: the author's page for hearing folders of downloaded sounds, picking
  some, editing them in Audacity and saving them to `assets/sfx/`. It writes assets and runs until
  stopped, so it has no allow rule.
- `devfmt.py --diff`: rewraps changed Markdown paragraphs to 100 columns (`--preview` to read
  first). Markdown only: the source trees are exempt, since Rust here still holds commented-out
  code. After editing `devfmt.py`, run `python3 <absolute path>/scripts/test_devfmt.py`.
- `jsonfmt.py`: lays out exemplar and catalog JSON as the editor writes it (`--check` changes
  nothing). Run it after editing one by hand.

## Rules

- Never commit or push; staging is fine. The author reviews and commits; draft the commit message: a
  short subject line (`feat:` / `fix:` / `refactor:` / `chore:` / `docs:` prefix, under about 72
  characters) ending with the chunk id, as `(PAN12)`, a blank line, then a body of bullets, one per
  change, wrapped at 72 columns.
- One chunk at a time. When it lands, in the same chunk: delete its roadmap entry, add its
  changelog line (the instructions are in a comment at the top of the file), and record new
  decisions, deferrals and issues.
- Every open item has a destination: a chunk in the roadmap, a deferral whose gate it really waits
  for, a line in `docs/later.md`, or an issue.
- Propose structural changes (new dependencies, replacing a subsystem) with a recommendation
  before writing code.
- Prefer Bevy's built-in replacements over third-party crates where one exists. Check the
  source Panoply builds, Cargo's checkout of the commit in `Cargo.lock`
  (`~/.cargo/git/checkouts/bevy-*/<short commit>/`), and its migration guides in
  `_release-content/migration-guides/`, rather than guessing APIs. `../bevy` is the author's
  working checkout, often on a branch.
- A reflected number someone will tune, in the property editor or the entity inspector, gets a
  `@Step`: one press of an arrow should make a small change that shows. Drags round to it too. Where
  the arrows' default step of 1 is right, as for degrees, it gets a `@Precision` instead, which
  rounds only drags. One with real bounds gets a `@ValueRange`, a hard limit, which the property
  editor shows as a slider.

## Verify

- `scripts/verify.sh`: cross-references in the ledgers and in `assets/`, the layout of catalog JSON
  and of changed Markdown paragraphs, `cargo clippy --workspace --all-targets` and `cargo test`. A
  warning is a failure.
- Runtime: shader and pipeline errors only appear at runtime. The remote driver's plans, in
  `plans/`, launch the game, send input, save screenshots under `remote-driver/` in Cargo's target
  directory, and quit. To write a plan, read `../bevy_remote_driver/docs/writing-plans.md`; for the
  steps, `class Driver` in `../bevy_remote_driver/src/bevy_remote_driver/driver.py`, and Panoply's
  own (`goto`, `camera`) in `plans/_panoply_driver.py`.
- Each plan file is a launch, and each launch's window takes focus from the author, who works during
  a run and takes a window closing for the run's end. Test a chunk's new behaviour in the existing
  plan it fits; a new file only for a new area.
- Run the driver as `/Users/talin/.local/bin/bevy-remote-driver` (the Bash tool's `PATH` lacks
  `~/.local/bin`), given the absolute path of a plan or of `plans/`: it builds the workspace that
  holds the plan, and a relative path resolves against the working directory, which may be another
  repo's. Never two runs at once: plans compete for the window and its timing.
- Plans run by what a failure costs (D112). A stage of the game's plans is tagged with its areas
  (`AREAS` in `plans/_panoply_driver.py`), and `smoke` if every run includes it; a new stage is not
  smoke unless its area has none. `portals.py` and `scroll.py` are tagged `rendering`. A stage's
  name is a tag too: `plans -t guard_talks` runs that stage alone.
- Each editor area has its own plan (`scenery.py`, `properties.py`, `terrain.py`, `realm.py`), run
  by its path. A plan clicks a rarely used editor feature at most once, to show it is wired, its
  logic checked by `cargo test`, and checks no overlays or layout. `species.py`, each species'
  fight, is skipped by a directory run: name it too when the chunk changed a species, its moves or
  combat's code.
- A chunk's end, in order: `scripts/verify.sh`; then stop and hand the build to the author to try;
  when they report back, one run, approved once: of `plans -t smoke`, with `-t` for each area the
  chunk touched and the plans of the editor areas it touched, by absolute path
  (`plans -t smoke -t goals`, `plans -t smoke -t rendering plans/terrain.py`); or, for the day's
  first chunk to run every plan, and for one that changed what every area shares (`panoply_core`,
  physics, loading, Bevy), of `/Users/talin/Projects/games/panoply/plans`, whose commit then says
  "Every plan ran" in a bullet (`git log --since=midnight` shows whether one has). Then one run of
  `plans/perf.py`, which the directory run skips, and whose line in `docs/perf.csv` goes in the
  chunk's commit; the commit message last. While iterating, run one plan by its path.
