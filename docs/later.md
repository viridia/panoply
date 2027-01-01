# Later

Work worth considering once the game is more complete, waiting on nothing in particular. Read it
once, after the first playable (PAN6): each entry then becomes a chunk in [roadmap.md](roadmap.md)
or is dropped. Work waiting on an event is in [deferred.md](deferred.md), whose counter numbers
these entries too.

- **X15** Merge each parcel's flora into a few meshes, as its ground is, trunks by vertex color and
  leaves by texture. Flora costs about 1.5 ms at distance 20 and 5 ms at 40 ([notes.md](notes.md)),
  nearly all of it for the number of entities.
- **X50** NPCs steering apart as they travel (R23, R86): a push that grows as the time to collision
  shrinks (Karamouzas, Skinner and Guy, Physical Review Letters, 2014), so that two meeting head-on
  swerve early and two walking abreast do not push. PAN90's push by distance stays for those at rest.
- **X119** Simulate the precincts within 8 m of each active portal's target, as faery did, so that
  actors seen through a portal move (R8).
- **X124** Area costs by haste, faery's `hurry`: an actor rushing an enemy cuts across a lawn, and
  presses past others where a calm one goes round (`NavCosts`, D145).
- **X142** A wounded character's walk, a limp or stagger: a gait among D48's motion states that a
  formula selects, where `Idle` (D123) covers standing only.
- **X262** A loot distribution and rebalancing pass: what containers and actors hold across the
  game, including whatever of faery's ([faery.md](faery.md), Inventories) is not yet placed.
- **X263** Spring bones: hair and hanging bits that swing, by a small simulation of chosen bone
  chains, run after the animation poses the rest. First slice: the humanoid's existing `hair` bone,
  with no new art, and the reshari's `tail`, one bone too, which retargeted clips hold still
  (PAN257). Then chains of two or three bones, for a rusalka's hair (PAN186), braids and sashes;
  skirts and cloaks last, since they need colliders on the legs.
- **X265** A glow around an actor, outside its black outline, as a special effect. To try first: a
  second, wider inverted hull on each outlined mesh, alpha-blended and fading as the normals turn
  edge-on. Its vertex shader pushes its depth back without moving it on screen, so that the body
  hides the color where a limb crosses it, but not so far that the ground hides it at the feet. To
  check: split normals, which leave gaps at this width, and parts that overlap and blend twice. If
  it will not do, a blurred mask of those actors at reduced resolution, an even glow at the cost of
  extra passes.
- **X266** Health bars in two or three widths, by max health, so that a full one tells a rat from a
  brute. The narrowest must still have room for its orbs.
- **X268** The editor shows an actor exemplar's portrait while the exemplar is selected, redrawn as
  its `PortraitFraming` changes, so that the framing can be adjusted there. Low priority: scenery
  mode's Show menu already does this for a placed actor.
- **X269** The navigation build insets drop-off edges: where a walkable surface ends with nothing to
  step onto within a climb, as a floor's open edge does, the mesh stops an agent's radius short of
  it, so routes keep off the brink. Edges that meet another surface, a stair's ramp or the next
  precinct are left alone. Today `build` (`panoply_nav`'s `clipping.rs`) insets only around
  obstacles, so `CliffHintFullWide` (`wall-tiles.exem.json`), an unseen wall with only a `hint`
  collider, is placed by hand along such edges, as on the lair walkway in the playground's
  `p000-p000`. Once the build does it, the exemplar and its 22 instances there go, and it goes from
  the converter too, or the next conversion brings it back.
- **X285** Stray cats about the towns, as decoration, not foes: they walk, sit, wash, stretch and
  sleep. The rig would start from `ursine.blend`'s, in a new file, with the spine split in two,
  since an arching back is most of what looks like a cat, and about four bones in the tail. The
  bear's clips would look like a dog's on it, so its own are made by script (PAN160). The model is
  the author's.
- **X298** Sheep, as decoration: they stand, graze and walk, and Thorne's flock is back in its pen
  once "Beware of Dog" (PAN313) is done, which until then shows an empty pen and bones. A rig like
  the canine's, its clips made by script. The model is the author's, or a CC0 one that suits.
- **X299** More people in Tambry: a son for the Adokkas, and Clyde Hardy, with a daughter, in the
  empty house. Clyde is no guard, which the town is too small for, but now and then walks its edge:
  a `Patrol` among his other goals, as Ivy's chores are. Outside the walls it strays into the next
  precincts, where a leg fails while that precinct is not loaded, so his tree must do something else
  then. Children at the farms come with each farm's quest (PAN274, PAN313 to PAN315). The children's
  models are I209's, and the dialogue the author's.
- **X272** The SAGA compiler warns, where today it has only errors: first of a quest's stage that no
  `next` or action leads to (D199), and of a `next` that repeats another. Not an error, which would
  stop a half-written quest from running.
- **X286** An overlay in the zoomed-out editor of how much scenery is where, a dot per fixture or a
  tint by density, drawn from the precincts' data, to find scenery deserts: terrain with nothing of
  interest nearby. The fixtures themselves are too small to see there, and PAN153b leaves them out.
- **X287** A main menu: a new game (X46), continue and load (PAN82), with startup's loading behind
  it (X22). The system menu then leads back to it, and loses New Game, which is there for testing.
- **X288** An actor who talks from its seat, an exception to R57 for a character of that
  temperament; today everyone stands up first. To settle: how a package chooses, and what a seated
  speaker does for a gesture, since `Converse`'s `StandGesture` is a standing clip.
- **X292** A fill for the biome brush (PAN40b): a click changes the connected region of one biome to
  another, as a whole forest to taiga.
- **X293** Lights that go on and off: `LightSource::enabled`, unread, which in faery named an
  instance property, as for a hearth that is lit or a lamp on a switch. Its flame and its
  `AmbientSound` would follow the same property.
- **X296** Carrying a load in both arms, as Fiona Cooper her wagon wheel (X231), a farmer a sack or
  a porter a crate: the load held as an `Equip`ped item is, and a carrying gait, which could share
  X142's. The clip is Quaternius's `Walk_Carry_Loop`, to retarget (D197). Worth it once several
  characters would carry something.
- **X294** Most of the story content in a private repository, with its own tests
  ([modding.md](modding.md), Packages), once the engine is nearly complete: until then the split
  would slow work on the engine, and content is here so that it can be tested. To settle: a game or
  a mod; what small world stays for the engine's own tests and plans; and git's history, which keeps
  what moved out unless it is rewritten or the public repository starts afresh.
