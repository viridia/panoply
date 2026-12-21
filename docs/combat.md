# Combat

Panoply's combat borrows its conventions from Bollywood and Hong Kong martial arts films, where a
fight is staged for the audience, not for realism ([goals.md](goals.md)). Each convention below could
also be a mechanic.

The conventions are a brainstorm, not requirements: an idea is adopted only where a decision says so
(D194, D151) or a chunk builds it (PAN111, PAN170). Tempo and The circle have been played in a
prototype; what is marked proposed below has not. Many conventions are film camera work (slow
motion, replays from several angles, entrance shots) and may not survive Panoply's overhead camera,
which looks down on the action from a fixed distance as Ultima's did.

## Conventions that are mechanics

- **Time scale follows significance.** Henchmen resolve fast, almost as a montage, one hit sending
  them flying. Rivals get full exchanges. A killing blow, a reversal or a critical choice drops into
  deep slow motion, with a replay from several angles. The system judges significance (a big swing
  in health, a story-flagged enemy, a near-death state), not the player, and keeps it scarce.
- **The circle.** Only a few enemies engage any one character, and the rest wait their turn (The
  circle, below). The screen shows a crowd fight; the player thinks about a small exchange.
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
- **The comeback.** Taking damage, or seeing an ally or someone protected threatened, builds Resolve
  instead of only draining the hero. At a threshold a short cinematic fires (a flashback, the hero's
  theme, a stance change) and the hero enters a comeback state: new moves, faster, heavier hits. The
  trigger reads the character's relationships and story, such as bonds and oaths. Open: whether
  combat needs Resolve at all. The prototype never tried it. It rewards being hit, where guarding
  and stepping are the skill, and in a fight that fades it pays out when things are already easing.
  Its best case is a fight that climbs (The circle, below), to a rival or a boss: what was suffered
  on the way up pays for the finishing move.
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
- **Nothing of the hero's recovers in real time during a fight,** since waiting is safe. Recovery
  follows beats (Healing, below).
- **With the hero down, beats pass by themselves,** so that followers still standing can finish the
  fight (R97).
- **Followers count beats as enemies do,** and their actions hand over none.
- **Skills work on the clock in whole beats,** given or taken once: a blow set back to its start, a
  foe kept from counting, an action that costs one less. Nothing is a tenth faster.
- **The player must be able to count.** Guard and Step ask whether a blow lands on this beat or the
  next. In the prototype, an outline that brightened as the blow neared lost the author fights that
  a notch for each beat won back. A change of color, brightness or pose says that a blow is coming,
  not when.

- **A full count waits.** An enemy closes on the hero as he counts, and a blow whose count fills out
  of his reach is held, ready, until the hero is in reach on a beat. Walking away only puts it off,
  and coming back meets every blow held. He stands his ground only for the swing, so no blow is
  thrown at air. In the arena, a blow that missed a hero out of reach let him kill both henchmen
  untouched, backing off as each count began.

Open: whether Step moves the hero, and how an enemy closes again. Step may be renamed: Dodge suits a
move made in place better than one that gives ground, and Evade suits either.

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
- **A fight is hardest at its start,** and fades as foes fall, when the foes are alike. Composing
  the order they step in is the answer to try (The circle, below).
- **A mix of foes is the better puzzle:** which to kill first is the ratio of the damage a foe deals
  to the time it takes to kill, and damage spread evenly is worst.
- **A dealt card is worth choosing when to play.** Against three henchmen the bot won 80% without
  one, 80% playing each at once, and 93% choosing its moment. A card that is always better than the
  regular attack, a finishing blow, was never a decision.

## The circle

- **Places, not heads.** A character has two places around them. An ordinary foe takes one; a
  swarming creature half, so that four rats fit, or a henchman and two rats; a great one both, and
  fights alone. It is one number per creature.
- **Only a foe with a place counts beats.** The others posture, taunt, circle, pick up weapons:
  busy, but not attacking. When a place comes free, the next foe steps in and starts his count from
  nothing.
- **It is a rule of the game, not staging.** With three places in place of two, the bot's wins
  against the same three henchmen fell from 80% to 30%, and no moment was safe for a slow blow. So a
  third place is kept for what the player will notice and understand: a boss who breaks the
  convention, or Gria inviting a crowd.
- **A fight is composed,** as music is, of tension and relaxation, with a dramatic finish. It may
  open slowly or with a bang. None of this is tried in the prototype, whose foes step in as listed,
  at once.
  - _Who steps in next_ sets the tension. With nothing authored, the worst come last (TV Tropes'
    Sorting Algorithm of Evil), and the brute who watches with his arms folded is a promise.
  - _How soon_ sets the relaxation: a place left empty for a few beats is a rest, the moment for a
    slow blow or a potion, which two engaged foes seldom leave.
  - _The finish_ must be hard alone, since one ordinary foe is little threat, or step in while a
    lesser one still stands.
- **A place is held or freed.** A foe stunned or shoved back still holds his, so nobody replaces
  him; one frightened off frees it, and another steps in.
- **A swarm gives one warning.** Four wind-ups at once are too many to read, so a swarm shares a
  signal, such as a rising chitter, for how bad the next beat will be.
- **Only the hero has a circle,** mostly. A follower is not the center of attention, or only
  briefly, so it fights in a mode (Followers, below), one of which takes the circle for itself.

Proposed: **the circle limits who may strike, not who may be struck.**

- **Reach decides who is hit.** The waiting stand beyond a blade's reach, so melee meets only the
  engaged, while an arrow, a volley or a fire storm hits whoever stands where it lands. So the hype
  man and the healer at the back can be answered, but not by everyone.
- **Striking a waiting foe is an investment.** He is doing no harm yet, so the beats spent on him
  let the engaged strike, and pay off when he steps in hurt, or never does.
- **Being hit brings nobody in, by itself.** A waiting foe who is struck reels, and stays waiting
  until a place is free, or one volley would break the circle. But his goals may escalate: a brute
  stung hard enough steps in over the count, for a fight or one blow and back out, so that striking
  him early, as from range where he cannot answer, has a price. The circle may then be over-booked,
  and nobody else steps in until it is not (X246).

**Where a foe stands is staging, apart from which place he holds.** Two places need no positions:
when one comes free, the nearest waiting foe takes it and closes from his own side.

- **A foe aims along his bearing** from the hero: at his own reach when engaged, on an outer ring
  beyond the longest reach when waiting. No foe picks a spot, so none walks to the far one or
  crosses the middle.
- **Bearings lag,** turning part of the way toward the foe's real direction each moment. The hero's
  facing plays no part, so his pivoting moves nobody; kiting swings the bearings behind him, and his
  pursuers run after him abreast, the waiting further back.
- **Bearings keep apart along the ring,** by a gap in metres of arc: the engaged from each other,
  the waiting from each other and from the engaged, so nobody stands behind a man in the circle.
  From far off, foes fan out abreast; a narrow way funnels them into file.
- **The waiting stand still** while the hero stays within a band, moving only when he leaves it. Lag
  and the band keep them looking like men in a fight, not machines solving for the best spot.
- **Flanking is by accident.** The gap is well under a half turn (60° to 90°, to try), since a foe
  at the hero's back is a wind-up the camera hides. To try: a weak pull of bearings into the
  camera's view, as films cheat attackers into frame.

An idea for later: **extras,** foes who never take a place and fall to one blow, there to be swept
away by a fire storm, as the films' cannon fodder are. They make a great blow look great without
weighing on the fight's balance, and the player must be able to tell them from foes who count.

Open: the outer ring's radius and gap, which decide how many waiting foes one area catches; and
whether area damage on them makes large fights too easy. A ranged foe's line of fire is X244.

## The action bar

At most ten slots, on the keys 1 to 0, in four groups (D194):

- **Basic**, three: the weapon's, or bare hands' (Basic skills, below).
- **Prepared** (perhaps to be named Mastery), three, chosen before an encounter, at the stand-off,
  as part of the build. A slot holds an active, always usable at its tempo price, or an opportunity
  action, dark until its trigger holds.
- **Fortune**, three: a hand dealt from a pool of about ten that the player curates. A pool not
  filled deals empty slots, so a pool thinned to the strongest few cards deals worse hands, not
  better: a deck-builder's thinning gains nothing. Heroic stunts belong here, such as a volley of
  arrows no archer could loose: dealt, one comes when the moment is right, where a skill always at
  hand would make it routine.
- **Fate**, one, the hourglass. For now it spends tempo for a new hand, a stand-in for something
  stranger and rarer, once play shows what the bar can bear.

Open: Step takes a slot, the same with every weapon, and has none above, where all three basic slots
are the weapon's. One answer gives the weapon two, its attack and one special, its defense becoming
a prepared skill.

- **Slots light up in place.** An opportunity action keeps its slot and hotkey, lit while its
  trigger holds or for a window of beats after it, and dims where it sits; a slot can show that its
  trigger is near. A talent's higher tiers widen its trigger or lengthen its window.
- **Fortune deals from the situation.** Dealt blind, a reaction can be dead: a riposte when nothing
  was parried. The prototype dealt only cards whose triggers held, by chance among them, into one
  slot: a card stayed three beats, and the next came no sooner than four beats after. The bot won
  more by it, but two questions are open: whether three slots dealt so are a hand or a flicker, and
  what the hourglass buys when the fight, not the player, calls the cards.
- **Cards to try,** beside the prototype's, both acting on a fight's composition (The circle,
  below):
  - _Quicken:_ the hero's next attack costs fewer beats, to no less than one, taken from its wind-up
    first. Playing the card costs a beat itself, so one that saves a single beat gains nothing but a
    better moment; it should save two, or bring any attack down to one.
  - _Send back_ (a working name; Intimidate and Distract are candidates): an engaged foe goes back
    to wait, and his place is freed for another, where Shove holds it. He loses his count, and the
    newcomer starts from nothing. It comes only when someone waits. Losing his nerve, he walks back
    himself, so it needs no displacement.
- **Where a skill comes from does not say where it sits.** A talent's, a trainer's or a book's may
  be a prepared skill or a fortune card; each skill's own data says which it can be.
- **A deck with a card for every moment,** proposed. Empty slots punish a thin deck only when cards
  are dealt blind; dealt by situation, a thin deck of the strongest just waits for its moments. So
  the deck is not a pile but a list of moments (a blow about to land, a foe nearly beaten, a foe
  waiting), and for each the player picks the one card that answers it.
  - Every moment has a plain card from the start, so the deck's size never changes: there is nothing
    to thin, and no card crowds out a better one.
  - A new card is an option for its moment, never a loss: take it or keep the old one.
  - Cards for the same moment are about equal in strength and differ in what they do; a rare moment
    may have stronger cards than a common one. The choice is how to answer, as Execute and Clemency
    both answer a beaten foe ([virtues.md](virtues.md), Combat skills).
  - Chance is left only where moments coincide. If that is too little luck, a moment may hold two
    cards and deal either.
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
  never is a balance problem. The prototype does this for rules of its own, with no map; the game's
  simulator (PAN168) is the same bots over the game's own skill assets, which needs only combat
  resolution that runs without presentation. Depth is the margin by which a bot that searches a few
  beats ahead beats a greedy one, which takes the best immediate payoff: if greedy play nearly
  matches search, there are no tactical choices to make, and a subtle action is one that search
  picks and greedy does not.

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

### During an action

Proposed, to be judged in play. An action plays out beat by beat, and the bar shows three waits that
must not look alike:

- **The whole bar waits for the action under way.** This is WoW's global cooldown, except that its
  length is the action's price. Every slot dims a little, together, and the one in use stays bright.
  No sweep runs on ten slots at once.
- **One slot recovers.** An action may need some beats before it can be used again, counted while
  others are used. No basic action does: its price is its limit. A recovering slot is dark, and a
  clockwise sweep uncovers it one wedge a beat, with the beats left as a digit. The sweep moves only
  as beats pass, so it stands still while the player thinks.
- **One slot has no occasion:** its trigger does not hold, or nothing is in reach. It is gray, with
  no sweep, since no count of beats will bring it back.

**The last beat takes the next action.** When an action's last beat begins, the bar brightens, which
says that a press now counts. The action pressed is rimmed, and starts as the other ends, so that
steady play has no gaps. Another press replaces it, and the same press again cancels it. A one-beat
action is all last beat, so cuts chain freely. Queueing saves no beats, only the pause, and costs
information: the player chooses before seeing that beat's blows. The queued action is dropped if the
one under way is interrupted, its target falls or its trigger closes.

Open: a Guard that holds has no known last beat. It could take a press at any time, to start once
the blow lands; a riposte cannot be queued behind it, since only the blow lights it.

## How a skill is built

Proposed; PAN111f builds the least of it that Guard and Step need. A skill in the prototype was one
record of numbers (price, wind-up, damage, block, cover, spread, halts, shoves): easy to tune, but
each new idea added another. faery's were data whose effects ran callbacks at fixed points of an
attack, `onAttack`, `onDefend` and `onTick` ([faery.md](faery.md), Combat): open-ended, but each was
code. Here a skill is data, as the first were, put together from pieces like the second's:

- **A skill** is an asset: its price and wind-up, whom it reaches, the trigger that lights it, its
  clip, and a list of effects.
- **An effect** is one of a small set: deal damage, take or give beats, move someone, apply a status
  and, later, lay an area. Its numbers are formulas.
- **A status** ([stats.md](stats.md), Statuses) lasts some beats or until an event. It carries stat
  modifiers and interceptors (X149), which are data too: when a blow is about to land on the bearer,
  take 60% off. So a defense is a status its user puts on himself.
- **A trigger** reads the state of the fight: an opening left on a foe, a wind-up one beat from
  landing. One skill enables another by leaving such a state, never by naming it, so any guard can
  open any riposte.
- **An odd skill** may have a scripted effect in SAGA, at the same points. If many need one, the set
  of effects is missing a piece.

### The space of skills

A skill is one choice from each row:

| Part  | Choices                                                                           |
| ----- | --------------------------------------------------------------------------------- |
| When  | always; while a trigger holds; for some beats after an event                      |
| Price | beats before it lands, and beats after                                            |
| Whom  | self, an ally, one foe, the foes beside him, everyone in reach, a patch of ground |
| What  | damage, beats taken or given, a move, a status                                    |
| Lasts | at once, some beats, until an event                                               |
| Opens | nothing, or a state that another skill's trigger reads                            |

Most combinations are pointless. One earns a slot by answering a question the others leave, so the
table is for finding gaps and near-duplicates, not for filling in. The ten defenses, sorted by it,
are four kinds:

| Kind     | Does                                      | Opens       | Skills                    |
| -------- | ----------------------------------------- | ----------- | ------------------------- |
| Soften   | Takes part off the blows of a beat        | the riposte | Guard, Parry, Bind, Brace |
| Avoid    | Takes all off, then leaves a beat exposed | nothing yet | Step, Slip                |
| Delay    | Takes the foe's beats, so no blow lands   | nothing     | Beat Aside, Snap Shot     |
| Displace | Moves the foe, or his weapon, out of line | varies      | Shove, Hook               |

Within a kind, skills differ by which blows they meet (one foe's or all, light or heavy), how much
they take off, how long they last and what they open. Avoid opening something of its own, a blow
from behind say, would make it the other half of Guard and riposte.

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

## Healing

The author's lean, after the Zelda games (_Ocarina of Time_, _Breath of the Wild_, _Tears of the
Kingdom_), none of it tried in the prototype. Health lost in one fight is still lost in the next,
until something restores it:

- **Food** heals slowly, **potions** faster, neither at once. Out of a fight they heal over time
  (X147); in one, by the beat.
- **Food makes an economy.** It is used up, so it is always wanted: a reason to earn coin, to pick
  herbs and hunt, and for a village to have a cook and a market (X205).
- **Sleep** restores it all.
- **Natural healing** is very slow, if there is any.
- **No follower heals.** One who did would be needed in every party, and the player would fight a
  rat for the free healing. A follower prevents damage instead.

Proposed, to go with it:

- **Every heal uses something up:** an item, or the night. The rat tempts a hero who heals for free
  as much as a follower who does, so Mercy's healing skills spend a supply, or make supplies do
  more.
- **No natural healing at all.** However slow, it pays the player to stand and wait, which sleep
  does in one step.
- **Food is for before a fight, potions for during one.** Nobody eats while in combat, but a meal
  already eaten goes on healing by the beat, so eating is preparation. Drinking costs beats and
  takes a prepared slot, so it needs an opening as a slow blow does.
- **One meal at a time,** so hours of cooking buy room for mistakes without making the hero
  unbeatable.
- **Eating is a row's action in the inventory,** as reading is, and what it is doing shows as a
  status on the portrait.

Open: dying restores all health too (R97), so it is a free night's sleep; perhaps the walk back, to
foes who have healed, is price enough.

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

### Wind-ups

What a wind-up must say, and what says it:

| Fact                | Told by                                                      |
| ------------------- | ------------------------------------------------------------ |
| How many beats left | Gems over the foe's head                                     |
| A blow is coming    | Posture, a highlight outside the black outline, a sound      |
| Heavy or light      | The last gem's shape or size, and posture; never color alone |
| Would this be safe? | Hovering an action, which marks who strikes during it        |

- **The gems** are an arc above the health bar, one a beat, drawn in `artwork/widgets/healthbar.svg`
  over a thicker bar than the game's, so they start smaller here: about 7 px, the last 10. They show
  over an unhurt enemy too, who has no bar (D192), and do not dim with the bar.
- **A gem flashes once as it lights,** then holds steady, to be counted. Two lit by one action flash
  in turn.
- **The last gem is the strike,** and lights as the blow lands, too late to warn. So it is larger
  and of its own shape while still dark, perhaps larger again for a heavy blow; it pulses slowly
  once the gem before it is lit, when the next beat strikes; and it flashes brightest.
- **Posture,** an idea not tried: play the attack's clip to its drawn-back pose, hold it while the
  beats are counted, and release it on the strike. It takes one number per clip, where to hold, and
  clips whose drawn-back pose reads from the camera.
- **No ring on the ground** under an enemy, where targeting rings stack. No signal may rest on
  telling small colored marks apart.

Open: the highlight's look, which PAN231 settles; whether posture reads at the camera's distance;
and how a swarm's shared warning looks.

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

A follower should solve a problem rather than add damage: give time, take a foe's, reach one outside
the circle. None holds a foe for a whole fight, which would decide it (What the prototype found). A
fight alone stays possible, but harder.

A follower fights in a **mode:**

- **A side fight,** one on one with a foe outside the circle.
- **Assisting** against a tough foe in the circle, or **guarding the hero's back.**
- **An area attack** on many foes.
- **Support:** buffing or shielding the hero or another follower.
- **Utility:** crowd control, debuffs, disarms.
- **Tanking:** the follower takes the circle for its own.

Proposed: what a mode does is where it puts the follower in relation to the circle.

- **Outside it,** a side fight takes a waiting foe, who counts no beats, so it shortens the fight
  and does not ease the circle: the mode safest to balance. An area attack reaches the waiting too.
- **At the hero's side,** guarding the back takes one of the hero's two places, so one foe engages.
- **In the circle's place,** tanking is the one mode that takes the pressure off the hero, so it
  lasts a few beats, or as long as the follower's health.
- **The follower chooses its mode,** as it chooses its moves, and the player may call for one.
- **Each follower is good at two or three modes,** which, with its pool, makes it part of the build.

Each may have a pool of its own. What a pool rewards pulls the party's preferences apart, so which
followers come is part of the build. First ideas, not settled:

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

Each virtue owns a kind of moment in combat, and its combat skills mostly answer it, from a prepared
slot or as fortune cards ([virtues.md](virtues.md), Combat skills).
