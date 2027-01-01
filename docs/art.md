# Art

The author's own tasks: art, data only the author can judge, and fixes made in Blender. Moved here
from [issues.md](issues.md) with their ids, so sessions do not read them at orient. An entry leaves
when done; numbers come from issues.md's counter.

- **I6** Two female gait clips in `humanoid-armature.glb` look broken in catwalk: `WalkFastFemale`
  has stiff arms (perhaps a bad bone export), and `RunFemale` is broken. Female archetypes play
  `RunMale` and `WalkFastMale` meanwhile, the player's among them. After PAN48's re-export from
  Blender 5.2, `RunFemale` looks odd but no longer broken, though its poses compare equal to the 3.5
  export's.
- **I18** `humanoid-armature.blend`'s `Face` and `Eyes` materials read `face-texture.png` from the
  old `fta-tiles` repo, which is nowhere on this machine, so `HumanMaleForm` exports without that
  texture. Find the image in faery's assets under another name, or drop the texture.
- **I21** The chaparral biome has no ground texture: `GroundMaterialCache::get_material` leaves its
  surface out of the layers, so the ground fades to bare dirt toward a chaparral corner. faery
  painted it as moss is painted, with its own texture, between taiga and sand.
- **I23** The marble palace's walls are smooth-shaded in many places that should be flat. Possibly
  from PAN50's move to 5.2, which replaced Auto Smooth: comparing a wall's vertex count in the 3.5
  and 5.2 exports would tell, and if so other scenery may share it. A batch repair leaves out the
  stick walls, whose smooth shading looks good. Hard edges split the normals `outline.wesl` extrudes
  along, so check the corners for cracks.
- **I55** Two floors differ from faery's `floor-tiles.json`: `RoughStone` uses `rough-stone.png`
  with no raise where faery used `rough-stone-warm.png` raised 0.02, and `IceCavefloor` has
  `sides: false` where faery drew its sides. Which is meant is the author's call; the catalog keeps
  Panoply's.
- **I72** Five portals have no target: in the playground, `sp1`, `mbep1` and `mbep2` (`p000-p000`)
  and `kwbp0` (`p002-p000`) name no realm; in `holm-underground/p016-p013`, a portal with no
  instance id targets `holm-overland` at `[0, 0, 0]`. Connect each to its other end (Connect… in the
  instance's pane), or delete the test portals no one needs.
- **I110** The guardsman's `Dance1` puts his arm through the lair's wall at his path's north-east
  corner: the clip, AI-generated, wanders from the origin. A clip that stays in place, or a pose
  corner further from the wall; the fix may not be art alone.
- **I120** Better sounds for the palisade's stick wall door (`StickWallDoor`), which borrows the
  cottage door's `door-open` and `door-close-heavy`, as faery's did.
- **I121** Chimney smoke, subtler than the campfire's: a particle effect made in Catalogs mode, and
  `ParticleEmitters` on `Chimney` and `ChimneyHalf` (`wall-tiles.exem.json`), which a wall may
  carry.
- **I124** Sigrid's broom goes through her skirt as she walks carrying it (PAN134r): the item's
  model hangs from `weapon.L` with nothing to offset it, so the fix is a slight twist in Blender,
  checked against the walk clips. I4 would show it without a trip to Tambry.
- **I126** Judge Fondamento as the reader's heading face once PAN78e shows a book, in its frame at
  reading size beside Corath, against Alegreya and Almendra (Google Fonts). Which heading suits
  which body is the hard part: the books should look like an artisan's work, not a machine's.
- **I146** Judge the paged reader by eye (`plans/game.py`'s `codex`, or a book from the inventory):
  Corath's emphasis, which Bevy slants, and the guillemet arrows, faint at the frame's edges. A
  slant whose angle or spacing against upright text reads badly is a slanted copy that
  `font_corath.py` builds; the arrows' size is `ARROW_SIZE` in `reader.rs`.
- **I134** The humanoid faces are too low-poly for portraits, where they are seen close: more
  geometry about the eyes, nose and mouth, so the banded light (D165) has shapes to fall on. Judge
  in scenery mode, the Show menu's Portraits on. The heads have 100 to 200 polygons, and some may
  need only their normals adjusted. Edit the head of the female `WithDress` or the male `WithTunic`,
  and `copy_heads.py` copies it to the other outfits. `CityGuard` keeps a face of his own, and
  `WithJerkinHooded`, whose head is mostly hood, is done by hand. `HumanMaleFace.png`, which all
  share, is 128 px, too coarse for a portrait's eyes: the UVs allow a larger one.
- **I191** The character menu's frame, in Inkscape ([character-menu.md](character-menu.md), Look):
  the shared parchment panel, selected row's plate, button and tab cartouche, and for each of the
  four tabs a color and a plant for the corners. PAN272 can land as a wireframe without it.
- **I143** Sounds still wanted, from faery's wishlist (`los-assets/src/sfx/sounds.md`), by where
  each is likeliest to come from. Recorded: a shack door's open and close (with I120's), footsteps
  on wood, stone, grass and puddles (8 to 12 takes each), harvesting a plant, chitinous clacking.
  Layered from recorded parts: sword on metal, claw, and second takes of the blows (X256). Designed
  or generated: fire and ice attacks (faery has `fireball-spawn` and `fireball-hit`). Either: cries
  of being hurt and dying for henchmen and kreekin (X264). Ambient loops, each a bed with spot
  sounds scheduled over it: meadow (faery's `meadow-1.ogg` is good), forest (faery has
  `forest-birds-ambience`), swamp, icy mountains, seashore (faery has `ocean-waves`), soft rain,
  caverns. A third party's sound needs a licence that lets the repo carry it (D81).
- **I147** In `KitchenStir` the spoon passes through the cook pot's lip. Standing 0.6 m from the
  pot's middle, Ivy stirs a circle 0.1 m in radius about 0.41 m ahead of her and 0.05 m to her left,
  while the opening is 0.23 m in radius, so the spoon reaches 0.34 m from the middle. She cannot
  stand nearer: her skirt already overlaps the pot's belly by 0.05 to 0.07 m, and by about 0.15 m at
  0.5 m, where the spoon would just fit. So the clip: the wrist tilted about 20° to send the spoon's
  bowl forward moves the circle about 0.15 m at the rim. Seen by the author; measured from the clip
  and the models.
- **I173** Tune the lighting by eye toward the painterly (pre-Raphaelite, art nouveau), from D30's
  balance: `Sunlight` and `HemisphereLight`, with `plans/lighting.py` (`SUN=`, `AMBIENT=`,
  `SHOTS=`), then repaint in Krita the textures that still don't fit; grass and cobbles may be too
  high-frequency. Outlines read a little thinner than in the old engine, and dark shadows hide them:
  compare its extrusion (units, any distance scaling) with `outline.wesl`. Some models still put
  `outline` on objects instead of materials, which the game ignores, to be moved in Blender.
- **I174** The bow's art, for PAN241. `RecurveBow` in `artwork/props/weapons.blend` is a static
  mesh: it needs a string bone and a draw clip. The shared humanoid clips lack the archer's draw,
  aim and release, and there is no arrow model.
- **I175** `DrawWeapon` made again for PAN223: the sword drawn from the hip, ending in the first
  pose of `CombatStance`, the feet planted throughout. The packs' `Sword_Enter` draws from the back,
  where a sword's missing scabbard shows. PAN268 tries it by script first.
- **I176** The battle axe has the wrong model, two-bladed: it should be a Viking axe, one small
  blade on a long handle ([combat.md](combat.md), Basic skills). The `BattleAxe` exemplar names the
  object of that name in `weapons.glb`, so the fix is in `artwork/props/weapons.blend`.
- **I177** Weapons look small in the dabori's hand, and its weapon bone is slightly off position.
- **I183** The slot color of Wit's skills (`artwork/icons/skills.svg`, Backdrops), revisited once
  the action bar has its final design, the present one being a placeholder. The 3-stop gold is
  lighter than the slot's rim, so the rim and the icon's white strokes are lost on it. If `util` and
  `special` come into use, their 2-stop versions are dark enough to pass for a grayed slot.
- **I186** A rusalka, made to serve for several creatures ([species.md](species.md), One model,
  several creatures). Suggested: begin from a copy of a dressed woman already on the humanoid rig,
  so that its clips work, with a long ragged dress that hides the feet, and hair, hem and claws as
  separate pieces. Weights, export and clips can be Claude's.
- **I193** A sound of its own for selecting a target, soft enough not to draw attention to itself.
  Every change of target plays `sfx/deselect.ogg` today, so a conversation plays it as it opens and
  as it ends. Once there is a file, `sound_target_change` (`target.rs`) picks between the two.
- **I203** The snake has no sounds of her own, for `CombatCries` on `Proto.Snake`: noticing,
  waiting, striking, struck and dying. Her head is one plain tone in
  `artwork/characters/SerpentSkin.png`, to be painted in grays, the nose at the top and the back at
  the right; `serpent_skin.py` will not paint over it.
- **I207** An icon for the wagon wheel as a quest item (X231), in `assets/icons/items/`.
- **I208** For Tambry's farms: withered, brown versions of Sadler's crops, a scarecrow, and the
  whirligig on it, a separate model with runes that glow (PAN314); icons for the whirligig and for
  the collar (PAN313) as quest items.
- **I209** Children of 10 to 13, boys and girls, in `artwork/characters/humanoid-child.blend`, on
  the adult skeleton and drawn smaller with `ActorScale`; Renna Harhap is the first (PAN274).
  `child_meshes.py` made the rough pass: a girl in `WithDress`, a boy in `WithTunic`. Finish one
  head before copying it to other outfits, then dress them unlike the adults: a shorter dress, short
  pants. `WithDress` has no legs above its boots, at 0.21 m. Long hair waits for a longer chain of
  hair bones (X263).
- **I210** A youth of 16 to 18, in `artwork/characters/humanoid-youth.blend`, on the adult skeleton:
  narrow shoulders, lanky limbs, a head slightly larger for his body. Darvi is the first;
  apprentices and young guards could follow. `child_meshes.py` made the rough pass, in `WithTunic`.
  Finish the face, which is still an adult's up close, before copying it to other outfits.
