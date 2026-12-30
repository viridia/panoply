# Goals

What Panoply is for. For how far the earlier engine got, see `faery.md`.

## The game

- A shipped game, on Steam, itch.io or another storefront.
- Innovative where it can be, not another Ultima or Wizardry.

## Story

- The idea is decades old. Hundreds of pages of story notes and quests exist, in HackMD and
  (an older version) in a Claude project.
- That is not nearly enough for a game this size. Filling the map with no story deserts takes
  about three times the design material there is now.
- LLM-designed quests come out formulaic and obvious, lacking both inspired novelty and
  deviousness. Quest design is the author's.

## Combat

- No fast reflexes required, but not strictly turn-based either. The hybrid timing and the
  curated skill sets (see `faery.md`) are experimental and open to revision.
- Turn-based combat feels artificial and arbitrary. Monsters waiting for the player is just as
  artificial, but the hope is that players accept it as a cinematic convention, like opponents
  taking turns in a martial arts film. Waiting monsters don't freeze; they idle.
- A brainstorm of film conventions that could become mechanics is in [combat.md](combat.md).

## Fun risks

- Whether a design is fun is known only once it is built and played, and many promising designs turn
  out tedious. The riskiest parts are built early and cheaply, and kept cheap to change: tuning is
  an edit to an asset, not a rebuild.
- The risks are combat, the skill trees and the virtue system ([virtues.md](virtues.md)). Quests and
  exploration follow established formulas.
- Combat comes first: the skill trees and virtues show only through it, so until combat is fun,
  nothing learned about them holds.

## Party

- At most two followers at a time: more would get in the way and make fights confusing. They have
  their own personalities and ambient dialogue, and must be recruited. How much the player directs
  them in a fight is undecided (R96).
- A dismissed follower walks out of sight and waits in town, where the player can ask them back.
- The world is open, so content can't assume the player's party: a quest must work with or
  without followers.

## Scale

The author's estimates for the finished world, for designs to size against:

- holm-overland has room for 841 precincts. The measure for filling it is about one interesting
  location to a precinct: a ruin, a bridge or a path, which wall tiles make easily, or a lair, which
  needs a hillside and a portal. It is approached, not reached.
- About 10% of them are dense, each with about a dozen actors, a dozen doors and a dozen containers.
- Most instances are local: nothing outside their precinct names them.
- Every actor has goals or dialogue. Actors point to dialogue as they point to meshes.
- About 10% of actors take part in a quest.
- Everything is compressed, as an open world's distances and a theme park's lands are: a book is a
  tract or pamphlet, the taste of literature without the length, and one volume of a multi-volume
  tract is the size of a short chapter.

## Art

- Panoply simulates genre conventions, not reality. Its art is a cinematic language of its own: the
  outlines, the art-nouveau palette and UI, the simplified character designs, the Bollywood combat.
  Retro is one item in the palette, not the theme.
- Motion and the camera follow the same rule, verisimilitude over realism: they are judged by how
  they read on screen.
- The homage is to the late-90s and early-2000s engines, built without their limits on CPU and
  memory, not to the limits themselves: no pixelated art, no deliberately low frame rate.
- 120 fps is the aim, because smooth motion feels good. It is polish, not play, which is never timed
  finely: a heavy moment may slow down, but below about 12 fps it stops being watchable.
- Characters and scenery are good enough at a distance. Close-up portraits are the weak spot.

## Modding

- The goal is new story content from modders, as in Skyrim. That needs a scripting language.
- Can be dropped if it proves too difficult.

## Data over code

- The north star: what the parameters of combat are, which stats exist, what an item can do, is
  authoring, not engine work, as in Unreal or Godot, where the engine is native and most content is
  Blueprint, GDScript or data.
- The reason: the engine is for games adjacent to Panoply that make other aesthetic and behavioural
  choices, another art style, another combat, other stats. Such a game changes assets and adds
  primitives, and does not rewrite the engine. A choice hard-coded in the engine's Rust is every
  such game's choice.
- Panoply will get nowhere near that generality, and a game that plays comes first. Each design asks
  how much of it can be content, and settles for less where generality would delay play.

## First quest: "A Free Lunch"

A fetch quest in the playground's lair, built before "Up in Arms" because it needs no combat
(PAN120). faery had its dialogue and quest. The steps, and what each needs:

1. A guardsman walks a patrol path, and makes a remark as he passes the player: patrol paths, goals,
   remarks.
2. Talking to him stops him and starts a conversation: an interaction on an actor, dialogue.
3. He answers questions: dialogue. Topics learned from his remarks come later (PAN120j).
4. A second, quest-specific set of lines replaces his goodbye: asked to leave, he says "Actually,
   before you go...", and asks the player to fetch the lunch he left in the other room: dialogue
   sets combined, quest stages.
5. The lunch is in a stone sarcophagus nearby, and the player takes it: containers, inventory.
6. Back with the guardsman, he accepts the lunch, which leaves the player's inventory: quest stages,
   item exchange.

## First playable: "Up in Arms"

The starter quest, mostly complete in faery. The steps, and what each needs:

1. Talk to NPCs and get the quest: dialogue.
2. Travel to Heron Creek Armory, far enough off that a player needs the map and a marker to find it,
   and meets a random encounter or two on the way, wolves perhaps. Straying too far southwest leads
   into the bandits' camp (X277): map hints, encounters.
3. Explore the abandoned keep, with a few hostile monsters, and its basement, reached through a
   portal: combat, enemy AI, portals.
4. Open a door with a button: a puzzle element.
5. Meet the antagonist: dialogue.
6. Fight the antagonist: combat.
7. Loot the body: items, containers.
8. Bring the quest item back to the quest-giver: quests, item exchange.

In faery the dialogue and item exchange worked; none of the combat did.
