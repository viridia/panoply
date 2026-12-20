# Combat

Panoply's combat borrows its conventions from Bollywood and Hong Kong martial arts films, where a
fight is staged for the audience, not for realism ([goals.md](goals.md)). Each convention below could
also be a mechanic.

This is a brainstorm, not requirements: an idea is adopted only where a decision says so (D194,
D151) or a chunk builds it (PAN111, PAN170). Many are film camera work (slow motion, replays from
several angles, entrance shots) and may not survive Panoply's overhead camera, which looks down on
the action from a fixed distance as Ultima's did.

## Conventions that are mechanics

- **Time scale follows significance.** Henchmen resolve fast, almost as a montage, one hit sending
  them flying. Rivals get full exchanges. A killing blow, a reversal or a critical choice drops into
  deep slow motion, with a replay from several angles. The system judges significance (a big swing
  in health, a story-flagged enemy, a near-death state), not the player, and keeps it scarce.
- **The circle.** Enemies engaged with any one character are capped, at about two. The rest
  posture, circle, taunt, pick up weapons or reposition: busy, but not attacking. When an engaged
  enemy falls, the next steps in. The screen shows a crowd fight; the player thinks about a small
  exchange.
- **Tempo.** Enemies act only as fast as the player does (Tempo, below). Precedents: Superhot, where
  time moves only when the player does; roguelike energy systems (Angband, DCSS); Slay the Spire's
  intents.
- **Support roles.** Henchmen who are not engaged act on the fight instead of on the hero:
  - grappler: holds the hero so an engaged enemy hits freely; breaking free is a choice;
  - weapon passer: feeds weapons or items to the attackers, and the throw can be intercepted;
  - blocker: closes exits and props, shrinking the arena and the options;
  - hostage-taker: threatens an ally or bystander;
  - saboteur: sets fires, cuts ropes, smashes lights, changing the arena over time;
  - hype man: raises the others' morale while he stands, and demoralizes them when he falls;
  - spotter: reveals the hero's position, weakening feints and stealth.

  These come from films set in modern times. Fantasy adds many more ways to stack the deck: healers,
  buffers, enchanters, cursers, and small tricks such as a bandit throwing sand in the hero's eyes or
  an orc lobbing a stink bomb into the arena.

  Support actions are slower than attacks and telegraphed a beat ahead ("he's circling behind you
  with a rope"), so the player chooses whether to deal with them rather than reacting.
- **The comeback.** Taking damage, or seeing an ally or someone protected threatened, builds
  Resolve instead of only draining the hero. At a threshold a short cinematic fires (a flashback,
  the hero's theme, a stance change) and the hero enters a comeback state: new moves, faster, heavier
  hits. The trigger reads the character's relationships and story, such as bonds and oaths.
- **The stand-off.** Before the fight, taunts and intimidation are actions. Their outcome sets
  initiative, morale, and whether henchmen run.
- **Props.** Arenas hold objects (ladders, chairs, chains, oil drums) that offer contextual actions,
  rewarding attention to the space rather than to menus.
- **Stances and styles.** Changing stance is a choice of tempo and commitment, not only of stats.
- **Arriving mid-fight.** A party member arrives or tags in partway through, with a slow-motion
  entrance: reinforcements, or a way to rotate who is active in a large battle.
- **Clearing the arena.** When the boss steps up, the remaining henchmen pull back to watch, and the
  fight becomes a duel: a clean phase for boss design.
- **Impact effects are information.** Hit-stop, speed ramping, loud foley and repeated angles signal
  a critical, a broken guard or a stagger.

## Tempo

A fight has one clock, which counts whole beats, and only the hero moves it (D200).

- **An action has a price in beats**, at least one, so that no turn is free, beside what it does. A
  heavy blow hits harder and gives the enemies longer; a weak, quick one can be the right one.
- **An enemy pays before he acts.** He commits to a move, counts beats toward its price, strikes
  when the count is full, and commits again. The count is his wind-up: the player answers it, sets
  it back or races it. Each enemy has a count of his own.
- **Walking costs the time it takes.** A beat has a length in seconds, and each beat's worth of
  walking is counted as it is walked; what is left over carries to the next walk, so short steps are
  not free.
- **Nothing of the hero's recovers in real time,** since waiting is safe. Recovery follows beats.
- **Followers count beats as enemies do,** and their actions hand over none.
- **Skills work on the clock in whole beats,** given or taken once: a blow set back to its start, a
  foe kept from counting, an action that costs one less. Nothing is a tenth faster.
- **The player must be able to count.** Guard and Step ask whether a blow lands on this beat or the
  next. In the prototype, an outline that brightened as the blow neared lost the author fights that
  a notch for each beat won back. A change of color, brightness or pose says that a blow is coming,
  not when.

Open: whether Step moves the hero, and how an enemy closes again; what an enemy does with his beats
while the hero is out of his reach.

### What the prototype found

A web page, `../combat_prototype` beside this repo, plays these rules with no map, against bots that
play hundreds of fights. Its numbers are starting points.

- **Step answers a heavy blow, Guard a light one or several.** Step is needed whatever the weapon:
  with only a cut and a guard, the searching bot won 2 of 100 fights with a brute and a henchman,
  and with a cut and a step, 83.
- **Guard holds until a blow lands,** then stops every blow of that beat, at 60%. It spares the
  player timing and clicks and does not overpower: doing nothing but guarding and riposting wins
  duels and little else. At 80% it begins to.
- **A riposte keeps the guard up,** at the same 60%. Undefended, it was rarely worth using with a
  second foe near.
- **A heavy blow is the easier to answer,** being slow. A disarm that takes it away and leaves the
  quick ones makes a foe more dangerous; it should weaken every blow.
- **One foe fewer is worth far more than its share.** The bot kept 92% of its health against one
  henchman and about 40% against two, so a follower who holds a foe for the whole fight would decide
  it.
- **A fight is hardest at its start,** and fades as foes fall, unless something answers their
  falling.
- **A mix of foes is the better puzzle:** which to kill first is the ratio of the damage a foe deals
  to the time it takes to kill, and damage spread evenly is worst.

## The action bar

At most ten slots, on the keys 1 to 0, in four groups (D194):

- **Basic**, three: the weapon's, or bare hands' (Basic skills, below).
- **Prepared**, three, chosen before an encounter, at the stand-off, as part of the build. A slot
  holds an active, always usable at its tempo price, or an opportunity action, dark until its
  trigger holds.
- **Fortune**, three: a hand dealt from a pool of about ten that the player curates. A pool not
  filled deals empty slots, so a pool thinned to the strongest few cards deals worse hands, not
  better: a deck-builder's thinning gains nothing.
- **Fate**, one, the hourglass. For now it spends tempo for a new hand, a stand-in for something
  stranger and rarer, once play shows what the bar can bear.

Open: Step takes a slot, the same with every weapon, and has none above, where all three basic slots
are the weapon's. One answer gives the weapon two, its attack and one special, its defense becoming
a prepared skill.

- **Slots light up in place.** An opportunity action keeps its slot and hotkey, lit while its
  trigger holds or for a window of beats after it, and dims where it sits; a slot can show that its
  trigger is near. A talent's higher tiers widen its trigger or lengthen its window.
- **A dealt reaction can be dead:** a riposte dealt when nothing was parried wastes a slot. Either
  the pool holds only actives, opportunity actions staying in the prepared slots, or it deals only
  from the cards whose triggers hold, by chance when more do than there are slots; the second makes
  fortune the fight's situation as much as luck. Open.
- **Nothing out of turn.** A reaction is a window after an event (a riposte), a window during an
  enemy's wind-up (an interrupt, taking the action before his count fills), or automatic, a modifier
  with no button and no slot.
- **Option escalation** unlocks the groups in stages: the basic group first, then prepared slots,
  then the fortune hand once the pool can fill it. Past ten slots, complexity grows through wider
  triggers, enemies with more kinds of telegraph, and stances, each a bar of its own, unlocked late.
- **Against a single best path:**
  - Encounters vary and can be read beforehand (at the stand-off), so no loadout suits every mix of
    enemies: archers want gap closers, a healer behind the line wants interrupts, a crowd wants area
    attacks.
  - Rivals who see the same move twice learn to read it.
  - Few actions modify other actions; most broken combos come from those.
  - Six to eight prepared and fortune actions prove the bar before it grows.
- **A headless simulator** runs encounters thousands of times with simple bot policies, reporting
  win rates and how often each action is chosen and used; an action chosen almost always or almost
  never is a balance problem. Abilities are assets and formulas (PAN170, [saga.md](saga.md)), so
  this needs only combat resolution that runs without presentation. Depth is the margin by which a
  bot that searches a few beats ahead beats a greedy one, which takes the best immediate payoff: if
  greedy play nearly matches search, there are no tactical choices to make, and a subtle action is
  one that search picks and greedy does not.

The bar is a row of separate slots between two end caps, its groups parted by a small gold dingbat.
Until there is artwork, a slot is a gold square with rounded corners, filled with a gradient in its
group's color, holding the action's icon and, in a corner, its hotkey's digit. An action that cannot
be used is grayed. A hovered slot lifts a little, and a used one pulses. Showing, the bar slides up
from the bottom; hiding, down; the end slots lag behind the middle, so that in motion it is a
shallow chevron. When a slot is added, the others part to open a gap, and it slides in.

The bar shows while the target can be fought, while the player is in combat, and while the player
peeks at it. Combat is threat toward the player (R62), which an attack gives the attacked
(`provoke(self)`), so targeting a combatant brings up the bar without starting combat. Escape only
lets go of the target: before combat the bar goes with it; in combat, combat keeps it. X peeks, to
see what the bar holds out of combat, until X again, a change of target, combat starting or ending,
or a conversation starting. The bar and a conversation never show together: the player cannot start
one in combat (Talk's `when`, `in_combat()`), and one takes the bar's place.

## Basic skills

The basic group comes from the weapon in hand, or from bare hands: a regular attack, priced at a
beat, and two specials. Between them the three meet two of a fight's three needs:

- **A hard hit.** It costs more beats, some of them before it lands, when the enemies may strike, so
  it can be interrupted as theirs can.
- **A crowd.** Every foe within reach at once, each hit for less than one alone. It is a hit, not an
  area state (Areas, below), which lasts.
- **A defense**: how the weapon deals with a wind-up. Hitting back is the riposte's, an opportunity
  action.

The need a weapon leaves is its gap, which the bar's other groups fill: a second weapon, a prepared
skill, a dealt card. Step answers a wind-up with any weapon, by leaving reach, so a weapon without a
defense still has one.

| Weapon                 | Regular | Special      | Special    | Gap      |
| ---------------------- | ------- | ------------ | ---------- | -------- |
| Broadsword, shortsword | Cut     | Lunge        | Parry      | crowd    |
| Sabre, cutlass         | Slash   | Crescent Cut | Beat Aside | hard hit |
| Dagger                 | Stab    | Backstab     | Bind       | crowd    |
| Battleaxe              | Chop    | Cleave       | Hook       | hard hit |
| Mace, warhammer        | Bash    | Slam         | Brace      | crowd    |
| Staff                  | Rap     | Sweep        | Shove      | hard hit |
| Bow                    | Shoot   | Aimed Shot   | Snap Shot  | crowd    |
| Unarmed                | Punch   | Throw        | Slip       | crowd    |

| Special      | Meets    | Does                                                   |
| ------------ | -------- | ------------------------------------------------------ |
| Lunge        | hard hit | Extra reach                                            |
| Aimed Shot   | hard hit | Hits far harder                                        |
| Backstab     | hard hit | Hits hard from behind                                  |
| Slam         | hard hit | Breaks a guard                                         |
| Throw        | hard hit | Moves the foe                                          |
| Crescent Cut | crowd    | Each foe in front, in an arc                           |
| Cleave       | crowd    | Each foe in reach                                      |
| Sweep        | crowd    | Each foe in reach                                      |
| Parry        | defense  | Opens the riposte                                      |
| Beat Aside   | defense  | The foe loses some beats                               |
| Bind         | defense  | Catches the blade on the dagger's guard                |
| Hook         | defense  | Drags the weapon down, leaving the foe open            |
| Brace        | defense  | Takes the blow, reduced                                |
| Shove        | defense  | Pushes the foe back                                    |
| Snap Shot    | defense  | Spoils the wind-up, for little damage                  |
| Slip         | defense  | The foe overbalances                                   |

- **A pair shares its skills.** The second of each pair differs in its numbers: a shortsword has
  less reach, a cutlass less reach and more damage.
- **The axe and the sabre** both meet crowds and lack a hard hit; their defenses part them. Hook
  leaves the foe open, for a fighter who presses; Beat Aside takes his beats, for one who sets the
  pace.
- **The dagger** may not read at the camera's 20 m, as a rapier's thin blade did not, which is why
  there is none. If its motion does not carry it, Backstab's step behind the foe, it is a sidearm
  that Quick Change brings out ([learned-skills.md](learned-skills.md)). Backstab needs facing.

### Tools and weapons

A weapon improves in two ways, which do different things:

- **Its class changes the skills.** A tool fought with has the regular attack and one special, and
  lacks the defense, so only Step answers a wind-up. A weapon made for fighting adds it.
- **Its quality changes the numbers.** A pot-metal sword, a rusty one and a good broadsword have the
  same three skills, at different damage, speed and reach.

| Tool                     | Skills         | Becomes         | Adds  |
| ------------------------ | -------------- | --------------- | ----- |
| Axe                      | Chop, Cleave   | Battleaxe       | Hook  |
| Smithing hammer, pickaxe | Bash, Slam     | Mace, warhammer | Brace |
| Kitchen knife            | Stab, Backstab | Dagger          | Bind  |

The first weapon fills the basic group's third slot, so the bar grows from gear before talents: the
farmhand becomes a fighter. A tool still serves against a wolf, and is what villagers and bandits
carry, which tells the player whom they face. Bare hands keep all three, Slip included, so dropping
a pickaxe to fight unarmed trades the hard hit for a defense. Open: the staff is both a tool and a
weapon; the plain staff could be the tool, and the orbed one is a mage's.

### Stunts

A heroic stunt, such as a volley of arrows, which no archer can loose, belongs in the fortune pool
rather than the basic group or a trainer's teaching: dealt, it comes when the moment is right, where
a skill always at hand would make it routine.

### Notes

- **Broadsword and bow first.** They are the furthest apart, so if the rules suit both, the rest
  should fit.
- **Cost to build.** The humanoid skeleton has `Punch`, `Lunge`, `SlashHorizontal` and
  `SlashVertical`; the bow has no clips, and no weapon has one for its defense. Shove and Throw need
  displacement (PAN170e).
- **Aimed Shot's close-up**, down the arrow's shaft to the archer's eye in bullet time, is kept for
  a shot that kills or turns the fight, as time scale follows significance, if it survives the
  overhead camera at all.
- **Upgrades.** A trainer swaps a basic skill for a variant in the same slot (a lunge for a low
  thrust that slows), a choice rather than a pure gain. A talent modifies whichever is there: after
  a parry, the next hard hit has no wind-up.
- **Names.** WoW's plain verbs suit (Slam, Rend, Sap, Overpower); its coined names (Kidney Shot,
  Slice and Dice) read as borrowed.

## Sprawling

Whoever is tripped is Sprawling, a status ([stats.md](stats.md), Statuses), the same for the hero
and everyone else (D151):

- It lasts until its bearer gets up, not for a time. The hero's bar goes dark but for Get Up, whose
  price is in beats; an enemy counts beats to rise.
- Someone just risen cannot be tripped again until they have acted, or the beats from one trip would
  buy the next.
- A trip winds up first, so it can be read, and slipped or stepped away from.
- A fall needs room, or the body goes through a wall. The clips fall in place, reaching about 1 m
  behind and 0.8 m ahead of where the actor stands (`Knockdown`), and 1.3 m behind to rise
  (`KipUp`); a slide is the engine's, and stops short of what is behind. An actor with too little
  room is moved clear as it falls, and one with none staggers instead. `Knockdown` reads a little
  fast, so it is played slower than authored, by a rate set in the game.
- How someone rises can differ by who they are: a kip-up for the nimble, a slower rise for the rest.

## Lethality

A fight has a level, the same for both sides, which never changes while it lasts:

| Level  | What it is                                         | Lost when                      |
| ------ | -------------------------------------------------- | ------------------------------ |
| Bout   | A structured contest of two, which nobody may join | pride runs out                 |
| Brawl  | A non-lethal fight                                 | health falls to a marked line  |
| Battle | Anything goes, each side out to kill the other     | health runs out                |

- **The level comes from the NPCs**, whoever struck first. `Combatant` holds an actor's default,
  brawl (a guard, a townsman) or battle (a bandit, a monster), which a quest may override; in a
  mixed group the most lethal wins. A bout is never a default: both agree to it, by dialogue, a
  quest or a challenge.
- **No blood in a bout or a brawl.** Skills and weapons that would spill it are barred, and the bar
  swaps by itself: a staff in hand stays, and any other weapon gives way to bare hands. So the
  player cannot kill someone who only brawls.
- **Pride** stands in for health in a bout ("the only thing injured was his pride"), and health is
  untouched. It needs wounds of its own, or it is health renamed: a taunt, a heavy blow that misses
  or being thrown or tripped may cost more than a punch.
- **The line** in a brawl is about a quarter of max health, marked on the bar. Damage stops there,
  from bleeding and poison too. Whoever reaches it withdraws, and whoever starts below it yields at
  once.
- **The beaten yield**: they cannot be attacked or looted, and their threat clears. A quest reads
  the outcome: won, lost, forfeited or called off.
- **A bout's ground is open or closed.** In the open, straying too far from where it began forfeits
  it, after a warning short of the limit. A closed space has no exit until the bout ends.
- **Newcomers start a new fight.** When bandits attack two people sparring, the bout is called off
  with no winner and a battle begins, its sides drawn by disposition (X146). Both sparrers are the
  bandits' enemies, so they fight side by side, with no state for a temporary alliance. The old
  fight does not resume. Newcomers who are friends of one side join it: a brawl stays one if they
  too are brawlers, and otherwise gives way to a battle.

## Signals

What the player must read (an enemy's count, who is in the circle, which opportunity actions are
near) is carried by the presentation, never by numbers in the scene: particles, glows, emanations,
outlines, sound, the camera and time. Anime and fighting games already use effects this way, for
blows as for spells, so the vocabulary is one players know.

- **A channel suits the fact's shape.** What builds up shows continuously: an aura thickening, dust
  kicking up at an enemy's feet, a rising hum, as a heavy blow nears. It does not give the count,
  which is told in steps the player can number (Tempo, above). A threshold shows as an event: the
  eye glint before a strike, a sound sting, a beat of hit-stop, at the moment a decision is due. A
  state shows steadily: rim light, outline weight or framing for the enemies in the circle, the
  others visible but quiet.
- **Outlines are a channel** few games have: their width, color or pulse on the enemy about to act
  are cheap, already the look, and read in a crowd better than particles.
- **Tells belong to the creature.** The fact is shared (morale falling), its tell is each kind's
  own, named with the creature as data. Human henchmen take manga's emotion symbols (the anger vein,
  the sweat drop, the "!"), sweating when the hype man falls; insects chitter, clack their mandibles
  or flatten their antennae; a worm coils, pulls back or flushes color, as a cuttlefish does.
- **A salience budget.** Most channels are quiet most of the time, and the most urgent fact gets the
  strongest one. Only the engaged enemies and a telegraphing support role signal at all. A fact that
  can lose the fight shows on two channels, one of them sound, so a crowded screen cannot hide it.
- **Exact on demand.** The scene stays cinematic; numbers are the action bar's, when the player
  asks. Hovering an action marks the enemies who would strike during it, apart those whose blows it
  would avoid.
- **Health is the exception:** a bar of liquid over each of the wounded, with no number, bright at a
  blow and quiet at rest (D192). How badly someone is hurt is read too often, and too exactly, for a
  limp or a stagger to carry.
- **Tested by a stranger.** The simulator cannot judge readability. A staged screenshot shown to
  someone who does not know the rules: who strikes next, and which of the hero's moves is cheap now?
  If the picture answers, the channels work.

How effects are built is [particles.md](particles.md)'s.

## Areas

An area state is ground that changes the rules for whoever stands in it, as Divinity: Original Sin's
surfaces do: a shape (ring, cone, line, burst), a duration in beats, rule modifiers, and a tell.
Elemental areas, fire and ice, are the mages'. The hero is no mage, so the hero's areas are
psychological ground, the drama of the fight made visible as anime's auras make it: a ring drawn
around two duellists that no third may enter, a cone of fear from a stare, a line foes may not cross
while the hero stands, a burst of lost heart where a henchman fell. In the world the effect is real
(the foe hesitates); the aura is the camera's way of saying so, which no one in the world sees.
Areas combining, oil and fire, come later, as a table of interactions in data.

## Followers

A follower chooses its next move a beat ahead and keeps it, choosing again only when the move stops
making sense, so the player can plan around it. Its move shows: a decal under its target with a
symbol for the kind of move (strike, shoot, heal, area), an area move's whole footprint before it
lands, and the follower turned to face its target. Its signals are quieter than an enemy's.

Each character has a pool of its own; the hero's is Resolve. What a pool rewards pulls the party's
preferences apart, so which followers come is part of the build. First ideas, not settled:

| Follower  | Fills when                                        | Drains when                       |
| --------- | ------------------------------------------------- | --------------------------------- |
| Lydia     | she casts: heat builds, and overflow burns        | she holds back                    |
| Teliander | life ends nearby: foes fall, corpses, decay       | the hero spares them (Mercy)      |
| Javier    | he sees a technique he has seen before            | the fight brings something new    |
| Darvi     | he is outside the circle, unnoticed               | he is engaged                     |
| Shekku    | he watches one quarry, beat after beat            | the quarry changes, or he moves   |
| Gria      | she fights more foes than the circle allows       | the fight goes quiet              |

Gria's assumes the circle's cap is a convention foes keep, which she can invite them to break, not a
limit in the engine.

## Thematic skills

Each virtue owns a kind of moment in combat, and its combat skills are opportunity actions that
answer it ([virtues.md](virtues.md), Combat skills).
