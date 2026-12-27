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
- **The comeback,** proposed as _winds,_ not tried in the prototype. The health bar is what the hero
  thinks he has, not all he has. When a blow empties it and he has a wind left, he gets up: the rest
  of that beat's blows are lost, a short cinematic plays (a flashback, his theme, a stance change),
  and he has a sliver of health and an absorb (below) of perhaps half the bar.
  - It happens by itself, with no slot on the bar and nothing to press, and costs no beats.
  - The player's choice comes after. For a few beats the hero hits harder or faster, to press the
    attack or to drink a potion. Without that, a wind is only a longer health bar.
  - He has a few in each fight: none at first, one from the story, then up to three through Grit
    (Resolve, in [virtues.md](virtues.md)). Three of half a bar make 2.5 bars, so bosses met late
    are tuned for them. Being few, they do not reward being hit.
  - The first comes unannounced, in a fight the player thinks is lost.
  - They show as marks or gems on the outer rim of the health gauge: a setting for each he has
    earned, empty once spent, and of another shape than the notches of a foe's wind-up. None shows
    before the first wind, which it would give away.
  - The gauge empties completely, as only the dead's does, and holds there a moment before a gem
    goes out and the absorb fills it.
  - A wind's absorb lasts until the fight ends, so a hero nearly dead cannot let a rat bring him
    back to half. A potion drunk meanwhile restores health beneath it, which he keeps.
- **Absorbs,** proposed: a pool of temporary health, as WoW's damage shields are, which damage draws
  on before health. It goes when the fight ends, and some kinds after a number of beats.
  - The one soonest to expire is drawn on first, and a second of the same kind replaces the first.
  - Together they are at most the hero's max health, which the gauge can show
    ([portraits.md](portraits.md), Health gauge).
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

- **The approach is free** (D209). From when a foe notices the hero, everyone moves in real time and
  no beat passes, until the first engaged enemy has come up to the hero and stopped, well inside his
  reach, or has a hero who is walking in reach, or the hero uses a skill. Then the clock takes over,
  every count at nothing.
- **An action has a price in beats**, at least one, so that no turn is free, beside what it does. A
  heavy blow hits harder and gives the enemies longer; a weak, quick one can be the right one.
- **An enemy pays before he acts.** He commits to a move as he takes a place, even while the clock
  stands still, so that the player can plan for him; counts beats toward its price, closing
  meanwhile; strikes when the count is full, and commits again. He draws among the moves that reach
  from where he is, or among all of them if none does, since he must then close; an enemy who can
  strike from afar may rather stay back, which is his goals' choice (PAN171). The count is his
  wind-up: the player answers it, sets it back or races it. Each enemy has a count of his own.
- **Walking costs the time it takes.** A beat has a length in seconds, and each beat's worth of
  walking is counted as it is walked; what is left over carries to the next walk, so short steps are
  not free.
- **Enemies move by whole beats** (D209). As soon as any of a beat is walked, they have all of it to
  move in, and finish their step though the hero stops; then they stand until the next begins. Their
  blows still wait for the beat to pass.
- **Nothing of the hero's recovers in real time during a fight,** since waiting is safe. Recovery
  follows beats (Healing, below).
- **With the hero down, beats pass by themselves,** so that followers still standing can finish the
  fight (R97).
- **Followers count beats as enemies do,** and their actions hand over none.
- **Skills work on the clock in whole beats,** given or taken once: a blow set back to its start, a
  foe kept from counting, an action that costs one less. Nothing is a tenth faster.
- **The player must be able to count.** Dodge asks whether a blow lands on the next beat. In the
  prototype, an outline that brightened as the blow neared lost the author fights that a notch for
  each beat won back. A change of color, brightness or pose says that a blow is coming, not when.

- **A full count waits.** An enemy closes on the hero as he counts, and a blow whose count fills out
  of his reach, or while his back is to him, is held, ready, until the hero is in reach on a beat
  and he faces him: he stands and turns if that is all he lacks. An enemy keeps up with a hero who
  backs away, and strikes; turning and walking off outpaces him, but only puts the blow off, and
  coming back meets every blow held. He stands his ground only for the swing, so no blow is thrown
  at air. In the arena, a blow that missed a hero out of reach let him kill both henchmen untouched,
  backing off as each count began.

- **A guard is readiness, not the parry.** Everyone in a fight stands on guard between actions, and
  a Guard holds that stance; the parry plays as the blow comes, with the attacker's swing. A queued
  action cuts it short, so that no beat waits for it.

- **Dodge asks only about now** (D205): a beat in which every blow misses, then 4 to recover. In the
  arena the author began to play it by reflex, where Sidestep was a spreadsheet to consult between
  actions. The player reacts to the next beat, and plans past what he can foresee: whether to spend
  the dodge or keep it. In tandem with Guard, whose waiting recovers it, he sometimes has to take a
  hit. It meets every heavy blow of one foe, 5 beats apart, but not every jab. A jump or a duck from
  a blow that comes across, or a step aside from one that comes down, as it comes, or at once if
  none is due, brings him back where he began.
- **The game moves the hero unasked only for good reason.** Where he stands is the player's.

Open: whether damage varies by chance, by about 20%. Fights feel to the author more like chess than
a melee, his own mistakes the main chance in them, most made from impatience at defending again and
again. The skills that make openings (Riposte, PAN236) may answer that, so judge after them. Against
it: the player counts the blows a foe has left, and where his health is an exact multiple of a
common blow, a roll decides whether one more is needed. Foes' blows alone could vary, since the hero
takes many and the rolls average out.

### What the prototype found

A web page, `../combat_prototype` beside this repo, plays these rules with no map, against bots that
play hundreds of fights. Its numbers are starting points. It copies the game's skills, and tests
hold its rules to the game's. Its Lunge is the broadsword's Thrust (Basic skills, below).

The first seven findings are of the game's fight: Cut, Guard and Dodge, against henchmen who jab or
strike overhead, played by a searching bot that looks three actions ahead, 300 fights a figure. The
rest were made with Sidestep, two beats with the second exposed, in Dodge's place, and call a
henchman a foe who also had a swing, now the page's swordsman.

- **Dodge's cooldown is right at 4 beats.** At 5 it misses every other overhead, and wins fall from
  88% to 71% against three henchmen, 49% to 16% against four, and 100% to 86% against a brute and a
  swordsman. At 3 they are as at 4; at 2, 79% against four. Dodge is needed: with Cut and Guard
  alone, 1% against three.
- **Guard is worth much beside Dodge,** where beside Sidestep it added little. Without it, wins fall
  from 88% to 59% against three henchmen, 49% to 13% against four, and 71% to 32% against three
  swordsmen; against the brute the bot wins either way, keeping 52% of its health, not 71%. With
  Lunge on the bar, Guard and the Riposte it opens raise wins from 68% to 99% against three and 20%
  to 78% against four.
- **Four henchmen are an even fight by the rules alone.** The bot wins all its fights against one
  and two, keeping 91% and 61% of its health, 88% against three (36%) and 49% against four (26%).
  With Lunge and Riposte it wins 78% against four. Looking only at the action in hand, the greedy
  bot wins 42% against three and 7% against four.
- **A beat's rest when a foe falls costs the balance little.** With his place empty for 1 beat, now
  the default, the bot wins 87% against three henchmen, not 88%, and 45% against four, not 48%, 2000
  fights a figure; the greedy bot gains, 60% against three, not 46%. At 2 beats the searching bot
  wins 89% and 56%, at 3, 95% and 71%, so a longer rest is a way to ease a crowd. The other findings
  were made with none.
- **Against three henchmen, planning pays past three actions;** against four it stops there. Looking
  one to five actions ahead, 60 fights each, the bot won 60%, 63%, 82%, 92% and 97% against three
  henchmen; against four, 12%, 22%, 45%, 43% and 47%.
- **Queueing costs little until a skill answers what was just seen.** A bot that chooses in an
  action's last beat, before that beat's blows, wins 46% against four henchmen, not 49%, and as
  often against fewer. With Lunge it wins 44%, not 54%, and with Riposte too 46%, not 78%, since a
  Riposte cannot be queued behind the Guard that opens it. Waiting to see is always allowed, so that
  is the price of haste.
- **Dodge halves what putting blows off is worth, and leaves softening them alone.** Each skill was
  added to Cut, Lunge, Guard, Riposte and either Sidestep or Dodge, 200 fights a figure. With Dodge
  the bot defends less, 28% of actions against three henchmen, not 39%, and fights are shorter, 21
  beats against four, not 31, so a beat won back buys less.
  - Health gained against three henchmen, beside Sidestep and then Dodge: Slow 14 points and 8, a
    stun of 2 beats on the foe avoided 34 and 16, Rend over 3 beats 13 and 8, Stun All 13 and 11,
    Weaken 4 and 5. Against three swordsmen, Slow 25 and 5.
  - Weaken's wins against four henchmen rose by 7 points beside Sidestep and 15 beside Dodge.
  - Rend turns on its total, a Cut being 10 for the same beat. Over 5 beats, on the game's own bar
    against four henchmen, 10 was never used, 15 changed nothing (50% won) and 25 won 94%. A total
    of 18 pays only if it bleeds fast: 88% over 3 beats, 62% over 6, 53% over 9.
- **What a fight costs says more than whether it is won,** where a run of fights is what is balanced
  (Healing, below). A hero with 1000 health, too much to die, plays each fight, and the health he
  loses is its price, 100 fights a figure, with Lunge and Riposte on the bar
  (`tools/experiments/run.ts`). Against two, three and four henchmen, and a brute and a swordsman,
  the searching bot loses 95 in all, the greedy one 200, and one that only guards and ripostes 439.
- **Guard is 70% by that measure,** where 60% was the most by wins alone; the findings here were
  made at 60%. At 70% those three lose 83, 196 and 329, and the searching bot dodges nearly as often
  as before. At 80%, against henchmen, only guarding costs about what greedy play does, and the
  searching bot dodges less, 9% to 10% of its actions against a group of henchmen, not 12% to 14%.
- **Guard holds until a blow lands,** then stops every blow of that beat, at 60%. It spares the
  player timing and clicks and does not overpower: doing nothing but guarding and riposting wins
  duels and little else. At 80% it begins to. Holding is a one-beat Guard pressed until a blow
  comes, and the bot did as well with either: it saves presses, and gives up a known last beat.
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
- **A beat moved is worth having.** Swift Justice costs a beat and takes one off the next attack,
  from its wind-up first, so it saves nothing. The searching bot played it for 7% to 13% of its
  actions wherever Lunge mattered, and the greedy one never: it spends a quiet beat, often carries
  it through a Sidestep, and shrinks a Lunge to fit between blows, and no Lunge after it was
  interrupted. It added 4 points of health in the duel and 5 of wins against three henchmen without
  Parry. Dealt as a fortune card on a quiet beat, it added nothing: its worth is the choice of beat,
  which dealing takes away. Taking two beats off, the card began to pay against a brute and three
  henchmen, so a card whose worth is timing belongs in a prepared slot, or is dealt stronger.
- **A bleed pays only in a fight that outlasts it.** Rend cost a beat and bled 18 over 3, 6 or 9
  beats. A henchman falls within 3 to 8 beats, so in a duel the bot never used it, and against a
  pair seldom. Against three, without Parry, wins rose from 75% to 86%, 89% and 77%. The alternation
  foreseen, a bleed then a Sidestep, a defended beat that still deals damage, came with the
  shortest: half of all Rends were followed by a Sidestep, against a sixth of Cuts. At 9 beats the
  pattern was gone, and two foes bled at once in 16% of beats, at 3 in 2%. With Parry, the gain was
  3 points of wins.
- **A weakened foe's blows lose a share, or a fixed amount,** and which decides who gets it. Weaken
  cost a beat and lasted 6. Taking half, the bot put it on the brute and the henchmen; taking a
  fixed amount, on the rats, 76% to 88% of the time against a henchman and four of them. About 5 off
  matched half against the brute and three henchmen, but a fixed amount is a cliff: once it reaches
  a common blow (a bite's 3, a jab's 9) that blow is gone, and the gain leaps, from 82% of wins
  against three henchmen at 5 off to 96% at 7 and 99% at 9. A harmless foe also keeps his place, so
  a worse one waits, which may be much of the gain, not yet measured. A share is smooth, and keeps
  its worth as foes hit harder, where a fixed amount loses it.
- **A lone boss is not made hard by numbers.** A boss filling the circle, with the henchman's moves,
  from 100 to 300 health and from 1 to 2.5 times the damage, left the bot winning 91% to 100% of
  fights and keeping 40% to 57% of its health, about as against the brute and a henchman, whatever
  the numbers. One stream of blows can always be met: against 300 health at twice the damage, the
  bot sidestepped 820 times in 50 fights, 13% of blows landed, and a fight took 58 beats. Against a
  weak one it traded blows instead. So health sets a boss fight's length, not its difficulty, up to
  what the hero can live through (Healing, below), and damage only makes the bot defend; what makes
  a boss hard must defeat the answers.
- **An elite's defense should cost him next to nothing to raise.** A swordsman with one trick, a
  move he does to himself, beside a henchman, on the game's bar: a stance (60% off each hit until he
  strikes, or a hit of 20 breaks it) or light feet (the next two attacks miss). Raised in 2 beats,
  the blows he gave up made him easier than without it, the searching bot keeping 71% and 67% of its
  health, not 59%. Raised in 1, it kept 62% and 58%, while the bot that never looks at his defenses
  fell from 97% of fights won to 92% and 80%. So it punishes not reading him, and little else.
  Alone, either elite is as easy as the plain swordsman.
- **A stance that takes no beats is no harder than one that takes one.** Raised as a flourish
  ([foe-tricks.md](foe-tricks.md)), beside a henchman: at the second hit on him, the searching bot
  kept 60% of its health, and at the first, 56%, against 59% with no stance. The bot blind to
  defenses won 96% and 88%, not 97%. It is up only until he strikes, and of 50 health he seldom
  lives to raise it twice, so its cooldown (4 beats, 8 or never again) hardly mattered. What a
  flourish buys is the moment, and a foe who answers the player.
- **A foe must live to show his trick, and to use it.** In the author's first fight with that foe,
  he flourished at 15 health and fell to the next blow, a Finishing Blow that broke the stance and
  landed whole. Against a bar with Lunge and the cards, at 50 health, he flourished in 54% of fights
  and took 2.4 hits after; at 65, in all of them. So he now has 65, and a stance that softens the
  hit that breaks it too, which matters less: 2.7 hits after, not 2.5.
- **Three fortune slots are worth about half again the foes.** With two slots for a hand and one for
  a moment (The action bar), Lunge on the bar and all eight cards, the searching bot kept 90%, 74%
  and 93% of its health against two henchmen, three, and the duelist with one, against 67%, 35% and
  57% with no cards. Foes with 1.5 times the health and damage brought that to 76%, 39% and 73%. No
  one card did it: at a faster refill, taking out Charmed Life cost 5 to 9 points, and any other 5
  at most. Nor did a fast refill matter much, fights ending in 10 to 20 beats: the opening hand is
  most of it. At 16 beats to refill the hand and 12 between moments, cards were 26% to 30% of
  actions in those fights; at 8 and 4, over 40%, and the bot hardly defended.
- **Against three henchmen, the author spent about 60% of actions defending,** most against blows on
  consecutive beats, which no defense meets whole: Sidestep is open in its second beat, and Parry
  ends at the first blow.
- **Taking the counting away buys planning, and a complete display takes the eyes.** With a timeline
  of every foe's next blow on one axis, and the hovered action laid under it, the author made more
  long-term decisions, and looked at nothing else: it told when, whose and how it ended, so the
  scene had nothing left to say. The hovered action's own beats alone, in its button, added nothing
  beside the hover's marks: the gain was the beats ahead, compared across foes. Each foe's beats
  ahead in his own card landed between.
- **A wind-up reads as full when the next beat strikes.** Notches lit one a beat, the last as the
  blow lands, so a blow about to land showed one dark, read as not yet charged, and a full bar was
  never seen at a choice. The timeline's filled box in the next beat read at once. The author, a
  beat behind in the arena too, found why: his action is what unfreezes the fight, so it must come
  before the foes'. A full row is his chance to answer; one short of full, he acts once before it
  fills and once more before the blow. With the rows drawn so, he found fights vastly more
  intuitive, no longer a spreadsheet to consult, and felled three henchmen of four.
- **A beat no foe counts goes unfelt.** Accelerando, tried: after a run of actions with no blow
  landing, the next action's first beat was the hero's alone. After 2 such actions it came on about
  one action in three, a flat gain that the greedy bot drew on most: against three henchmen, health
  kept rose from 24% to 36%, and fewer actions defended. From 3 up it came on one action in six or
  fewer, and any blow that landed reset it, a parried one too. The author, playing at 3, felt
  nothing: under a clock that moves only when the hero acts, foes slower is only counts that did not
  move.
- **Tempo as a time signature was felt, and planned around.** From 1/∞, three actions in a row with
  no blow landing undefended stepped it to 1/4, then 1/3: every fourth or third beat the hero's own,
  at fixed places on the clock and gold in the beats ahead, a blow landing stepping it down. Against
  three henchmen the searching bot's health kept rose from 24% to 35%, the greedy one's from 17% to
  19%, so looking ahead paid. The author beat three henchmen untouched. Against the brute and a
  henchman the searching bot kept less, 43% against 54%, not yet explained.
- **Charmed Life is the strongest card tried.** Alone in the deck, every blow missing for four
  beats: against three henchmen the searching bot kept 49% of its health against 24% without it, and
  the greedy one won 60% against 27%, and 84% against 36% against the brute and a henchman, where
  the searching bot was dealt it 5 times in 100 fights, its play seldom letting two blows fall due
  together.
- **Flurry the bots could not judge.** Played as often as the prepared Quicken, it gained as little,
  a point or two, whether or not a Cut used a charge. A bot looking three actions ahead sees one
  Lunge after it, and none values a charge kept.
- **The findings above were made with Lunge at 3 beats and 40 damage;** from here it is 2 and 25, as
  the author played it, a 3-beat Lunge being a jab taken. Against three henchmen the searching bot
  then won 98% and kept 19% of its health, and against four, 56% and 10%.
- **Once the foes fall out of step, no beat is open.** The author landed a few good blows at the
  start, while the foes struck together, then struggled for room: between two henchmen's alternating
  jabs no beat came free, so a skill that modifies the next attack waited long for it (Flurry,
  Sidestep, Parry, Sidestep, Lunge).
- **One beat on the common blows is a cliff.** A beat more on both the jab and the swing made the
  author's fights trivial; on the swing alone, slightly easier.
- **Recovery after heavy blows opens room by degrees.** A blow's recovery is beats after it lands
  before its striker counts toward his next. Against four henchmen, the searching bot won 56% with
  none, 79% with 2 beats after the overhead, 81% adding 1 after the swing, and 97% with 1 after
  every move, the cliff again. The overhead's 2 and the swing's 1 raised Lunge from 20% of actions
  to 35% against three henchmen, and from 13% to 28% against four.
- **The searching bot was wrong until 2026-12-22,** and its figures above run low. It prized winning
  within three actions over any health, so it took a haymaker on a Parry for the riposte's sake
  where a Sidestep cost nothing; and it counted no charge or tempo. Corrected, with no card or
  tempo, it keeps 98% of its health against one henchman, 72% against two, 75% against the brute and
  a henchman, 40% against three, and 25% against four, winning 73% of those. Every change since
  moves the brute fight the way it moves the others.
  - Holding: Charmed Life is still the strongest card (40% to 75% against three), recovery still
    opens room by degrees, and tempo pays more than thought (40% to 68% against three, at 1/3).
  - Overturned: Flurry pays where foes are many, wins against four rising from 73% to 88%. The
    prepared Quicken adds nothing in any fight, and Lunge landing a beat sooner little but against
    the brute.
- **Planning pays two or three actions ahead, and no further.** Against four henchmen the bot won
  41% looking one action ahead, 64% two, 73% three, 75% four and 72% five; against two, or the
  brute, one or two was enough. A long-term decision has to come from something the fight keeps:
  tempo, a charge, a debuff.
- **Putting off the blow that is coming beats softening blows, or slowing later ones.** Slow (a
  working name; perhaps a Wit skill) cost a beat, and added one to the foe's wind-up under way and
  to each he began in the next 6. Against four henchmen the bot won 70% without it, 82% with Weaken
  and 100% with Slow, keeping 52% of its health; against three it kept 69%, not 40%. All of that
  came from the blow under way: putting that off and nothing else did as well, and slowing only
  later blows did nothing. The bot defended as often, so probably the gain is two blows brought to
  one beat, where one defense meets both.
  - At 2 beats it did as well, and defending fell from 44% of actions to 26% while Lunge rose from
    7% to 17%, the nearest thing yet to an answer to defending too much.
  - It may be too strong at a beat: against a lone foe, each press costs the beat it wins.
- **Sidestep stunning the foe it avoids turns defense into attack.** With 2 beats of stun, always
  on, the bot kept 72% of its health against three henchmen, not 40%, and won 98% against four, not
  70%, and Lunge rose from 8% of actions to 26%; with 1 beat, 57%, 94% and 20%. It is near Charmed
  Life in strength without being a card, so 1 beat is the place to start, as a talent on Sidestep.
- **A stun on all and one on the next attacks are even,** each alone in the deck: about 55% kept
  against three henchmen and 96% to 98% won against four. The stun on all cut defending from 44% to
  32% against four; the staggering blows left Lunge at 6%, since a Cut stuns as well for a beat
  less.
- **Walk It Off pays against few blows and hard ones.** Alone in the deck, the bot kept 93% against
  the brute and a henchman, not 77%, and 78% against two henchmen, not 71%, but 46% against three,
  not 40%, and nothing against four, where the next blow lands before it has healed. So it is a
  duelist's card, the opposite of the stuns.

## The circle

- **Places, not heads.** A character has two places around them. An ordinary foe takes one; a
  swarming creature half, so that four rats fit, or a henchman and two rats; a great one both, and
  fights alone. It is one number per creature.
- **Only a foe with a place counts beats.** The others posture, taunt, circle, pick up weapons:
  busy, but not attacking. When a place comes free, the next foe steps in and starts his count from
  nothing. A dead foe's place stays empty for a beat first, or until the player's action ends if
  nobody is left to face.
- **It is a rule of the game, not staging.** With three places in place of two, the bot's wins
  against the same three henchmen fell from 80% to 30%, and no moment was safe for a slow blow. So a
  third place is kept for what the player will notice and understand: a boss who breaks the
  convention, or Gria inviting a crowd.
- **A fight is composed,** as music is, of tension and relaxation, with a dramatic finish. It may
  open slowly or with a bang. Of this the prototype has tried only how soon: its foes step in as
  listed.
  - _Who steps in next_ sets the tension. With nothing authored, the worst come last (TV Tropes'
    Sorting Algorithm of Evil), and the brute who watches with his arms folded is a promise. He
    watches by choice, a goal of his own, and not by a fixed sequence (X260).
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

### Bosses

Proposed. Numbers do not make a boss hard, since one stream of blows can always be met (What the
prototype found). A boss throws curve balls, each defeating one answer, each with its own tell, so
it may surprise once and reads from then on. The tell is a shape or a posture, never color alone
(Wind-ups). Tricks that defeat the hero's attacks instead are pooled in
[foe-tricks.md](foe-tricks.md).

- **A blow that cannot be parried,** so Dodge answers it, if it has recovered.
- **A blow that cannot be dodged,** a sweep, so Parry answers it, or nothing does.
- **Two blows a beat apart:** small then large, the large landing once Dodge is spent; or large then
  small, the small landing after a Parry has ended.
- **Reading the player:** he holds his heavy blow until Dodge has been spent.
- **Phases** at thresholds of health, a henchman stepping in or the moves changing, each breaking
  the loop the last one taught; **escalation,** wind-ups shortening as the beats pass, so whittling
  costs; **feints,** only with a tell that tells them from blows.

### The challenge gradient

- **Farther from home, foes are stronger and the player has more answers,** so each place is a
  challenge to those who arrive when they are ready, and a boss to those ready for him. Going back
  is trivial, as it should be.
- **One henchman is the floor.** A single rat is slapstick. The first real foes are feral dogs and
  bandits.
- **Growth is abilities first,** with modest gains in health and damage, so an old fight is easy
  because the player has mastered it, not because a number has settled it.
- **A later fight feels harder as well as being so:** it lasts longer, and asks for more elaborate
  tactics. The two go together, since length alone is one loop repeated (What the prototype found).
- **No one skill carries a late fight.** The player works for it, and does not coast on the latest
  acquisition: a new skill opens a tactic, and a late fight asks for several.

## The action bar

Dodge, on the tilde key left of 1, then ten slots on the keys 1 to 0, in three groups (D194, D219):

- **Prepared**, six, one set for each weapon type and one for bare hands, filled by the player from
  the skills the hero knows, before an encounter. A slot holds an active, always usable at its tempo
  price, or an opportunity action, dark until its trigger holds.
  - Changing the weapon type in hand changes the set, and nothing else does. A change within a fight
    costs beats (PAN244), and a skill's cooldown is its own, the same on every set.
  - A type's set fills itself when the hero first holds one: attack, special, Parry and counter on 1
    to 4 (Basic skills, below), then the skills that suit any weapon. A new skill takes an empty
    slot. So a new player's bar works untouched, and a key means much the same with every weapon.
  - A skill that could never work with a type, as Thrust with a hammer, cannot be put in its set.
    One that depends on what is worn is dimmed while it is lacking: Shoot with no bow, Crescent Cut
    with a broadsword.
- **Fortune**, three: a hand dealt from a deck of ten that the player builds from about fifteen
  cards. Cards need not be balanced: hunting the best edge is part of a deck-builder's fun, and
  rarity bounds what a strong card does. Some modify other skills, which is part of what makes them
  strange. A deck not filled deals empty slots, so a deck thinned to the strongest few cards deals
  worse hands, not better: a deck-builder's thinning gains nothing. Heroic stunts and the strangest
  mechanics belong here, such as a volley of arrows no archer could loose: dealt, one comes when the
  moment is right, and stays special by being rare, where a skill always at hand would make it
  routine. A skill whose worth is choosing its moment, as Swift Justice's is, is prepared (What the
  prototype found).
- **Fate**, one, the hourglass, not settled. If it does not prove its worth, its slot becomes the
  seventh prepared. Proposed, after the fate points of _Fate Core_, which can take back a roll:
  turning the hourglass takes back the hero's last action. Fights here have few rolls, and the
  player's own mistakes are the main chance in them (Tempo, above), so a decision is what is worth
  taking back.
  - The fight goes back to just before that action, with everyone's health, places, counts, statuses
    and cooldowns, and the hand. One action and no more, so it undoes a mistake, not a fight.
  - The foes' moves and the cards come out as they did, so the player uses what he has just learned,
    and cannot fish for better luck.
  - It works on a killing blow, and lights as the hero falls.
  - It spends a point, and points last from fight to fight: one free in each would make careless
    play cost nothing. To begin with there is a single point, which sleep restores. Later, points
    might be earned by accepting trouble, as in _Fate Core_: a quest or a conversation offers one
    for the choice that costs the hero something.

- **Slots light up in place.** An opportunity action keeps its slot and hotkey, lit while its
  trigger holds or for a window of beats after it, and dims where it sits; a slot can show that its
  trigger is near. A talent's higher tiers widen its trigger or lengthen its window.
- **Fortune deals from the situation.** Dealt blind, a reaction can be dead: a riposte when nothing
  was parried. The prototype dealt only cards whose triggers held, by chance among them, into one
  slot: a card stayed three beats, and the next came no sooner than four beats after. The bot won
  more by it.- **A hand, and a moment,** being tried, since three slots dealt so would flicker. Two
  slots hold cards of use almost any time, dealt by chance from the start of a fight and kept until
  played. The third holds a card that answers what just happened, and goes when that has passed.
  Neither kind replaces the other. When two moments come at once, the deck's order settles it, and
  the card showing stays. The player sees only Fortune, and is not told of two kinds.
- **Slots grow with the deck,** proposed, in place of a deck not filled dealing empty slots: the
  first card brings a fortune slot, the fourth a second and the seventh a third. Size is then a
  choice, a thin deck of the strongest dealing fewer at once. Each card is dealt at most once a
  fight, or a deck of one strong card deals it whenever its moment comes, as Charmed Life alone did
  (What the prototype found): rarity is the card's, not the deck size's.
- **Cards to try,** beside the prototype's. A stun adds beats to a foe's count.
  - _Flurry_ (a working name; tried): Quicken for the next three attacks, any attack using one.
  - _Charmed Life_ (tried): for its beat and the next three, every blow misses the hero, whatever he
    does. It comes when two blows are due within two beats.
  - _A stun on all,_ for 2 beats, on the circle and those just outside it, followers' foes too.
    Every blow is delayed alike, so it buys time, but blows due together stay together.
  - _A stun on the next few attacks,_ a beat on each foe hit. A Cut costs a beat, so the foe cut
    gains nothing while the charges last: they are few. Stunning one of two blows due together parts
    them.
  - _Misdirection:_ a foe whose blow Dodge avoids loses a beat, not stunned but unsure where the
    hero is. It buys offense after.
  - _Walk It Off:_ dealt after a blow lands, it heals that blow over the next ten beats, ended by
    the next blow landing; a new one replaces the old. Fighting clean for ten beats is its price, a
    goal held over many actions. It undoes one blow, not a heal, so it restores nothing lost before
    (Healing). Passive, it would erase chip damage in a duel and never pay against a crowd, whose
    blows land every beat or two; played before the hit, the counts make it a weaker Parry. Its
    chain is [talents.md](talents.md)'s.
  - _Send back_ (a working name; Intimidate and Distract are candidates): an engaged foe goes back
    to wait, and his place is freed for another, where Shove holds it (The circle, below). He loses
    his count, and the newcomer starts from nothing. It comes only when someone waits. Losing his
    nerve, he walks back himself, so it needs no displacement.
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
- **Option escalation:** the prepared slots fill as skills are learned, from a tool's two, and the
  fortune hand comes once the pool can fill it. Past ten slots, complexity grows through wider
  triggers, enemies with more kinds of telegraph, and a second weapon's set.
- **Against a single best path:**
  - Encounters vary and can be read beforehand (at the stand-off), so no loadout suits every mix of
    enemies: archers want gap closers, a healer behind the line wants interrupts, a crowd wants area
    attacks.
  - Rivals who see the same move twice learn to read it.
  - Only fortune cards modify other actions. Most broken combos come from those, and a card dealt
    rarely breaks only the moment it comes in.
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
Until there is artwork, a slot is a gold square with rounded corners, holding the action's icon and,
boxed in the top right corner, its hotkey's digit. It is filled with a gradient, red for an action
that strikes a foe and blue for one that does not, whatever its slot, muted for a basic skill and
vivid for any other (`artwork/icons/skills.svg`, Backdrops). An action that cannot be used is
grayed. A hovered slot lifts a little, and a used one pulses. Showing, the bar slides up from the
bottom; hiding, down; the end slots lag behind the middle, so that in motion it is a shallow
chevron. When a slot is added, the others part to open a gap, and it slides in.

The bar shows while the target can be fought, while the player is in combat, and while the player
peeks at it. Combat is threat toward the player (R62), which an attack gives the attacked
(`provoke(self)`), so targeting a combatant brings up the bar without starting combat. Escape only
lets go of the target: before combat the bar goes with it; in combat, combat keeps it. X peeks, to
see what the bar holds out of combat, until X again, a change of target, combat starting or ending,
or a conversation starting. The bar and a conversation never show together: the player cannot start
one in combat (Talk's `when`, `in_combat()`), and one takes the bar's place.

### During an action

An action plays out beat by beat, and the bar shows three waits that must not look alike:

- **The whole bar waits for the action under way.** This is WoW's global cooldown, except that its
  length is the action's price. Every slot dims a little, together, and the one in use stays bright,
  unless it must recover. No sweep runs on ten slots at once.
- **One slot recovers.** An action may need some beats before it can be used again, counted while
  others are used, as Dodge does. A recovering slot is dark, and a clockwise sweep uncovers it one
  wedge a beat, with the beats left as a digit. The sweep moves only as beats pass, so it stands
  still while the player thinks.
- **One slot has no occasion:** its trigger does not hold, or it has no target. It is gray, with no
  sweep, since no count of beats will bring it back. A target out of reach does not gray it: using
  it walks the hero there first (D212), its slot rimmed until he strikes. Only a skill that needs an
  opening is gray then, since the walk would close it.

**The last beat takes the next action.** When an action's last beat begins, the bar brightens, which
says that a press now counts. The action pressed is rimmed, and starts as the other ends, so that
steady play has no gaps. Another press replaces it, and the same press again cancels it. A one-beat
action is all last beat, so cuts chain freely. Queueing saves no beats, only the pause, and costs
information: the player chooses before seeing that beat's blows. The queued action is dropped if the
one under way is interrupted, its target falls or its trigger closes.

A Guard that holds has no known last beat, so it takes a press at any time, to start once the blow
lands. A riposte cannot be queued behind it, since only the blow lights it, nor behind anything
else, since the next beat closes the opening. With the target not open, it strikes the nearest foe
who is, and leaves the target as it was.

## How a skill is built

Built as far as Guard, Dodge, Riposte and Thrust need (`combat_skill.rs`): no formulas or scripts,
and as effects only damage and a status. A skill in the prototype was one record of numbers (price,
wind-up, damage, block, cover, spread, halts, shoves): easy to tune, but each new idea added
another. faery's were data whose effects ran callbacks at fixed points of an attack, `onAttack`,
`onDefend` and `onTick` ([faery.md](faery.md), Combat): open-ended, but each was code. Here a skill
is data, as the first were, put together from pieces like the second's:

- **A skill** is an asset: its price, wind-up and cooldown, whom it reaches, the trigger that lights
  it, its clips, each with a speed, and a list of effects.
- **An effect** is one of a small set: deal damage, take or give beats, move someone, apply a status
  and, later, lay an area. Its numbers are formulas.
- **A status** ([stats.md](stats.md), Statuses) lasts some beats or until an event. It carries stat
  modifiers and interceptors (D204), which are data too: when a blow is about to land on the bearer,
  take 70% off. So a defense is a status its user puts on himself.
- **A trigger** reads the state of the fight: an opening left on a foe, a wind-up one beat from
  landing. One skill enables another by leaving such a state, never by naming it, so any guard can
  open any riposte.
- **An odd skill** may have a scripted effect in SAGA, at the same points. If many need one, the set
  of effects is missing a piece.
- **A skill can be read, not only run.** An NPC choosing a move asks what each would do: the damage,
  the beats given or taken, which blows it answers, what it opens. Each effect, status and trigger
  in the set answers for itself, so a skill put together from them needs nothing written about it. A
  scripted effect cannot, so it declares an estimate, or no NPC chooses it. The prototype's bots
  have only the other way, playing each action out on a copy of the fight; and since each new status
  there is a new number, their score of the result has to be told what each is worth, and misjudged
  Flurry for want of it.

### The space of skills

A skill is one choice from each row:

| Part   | Choices                                                                                      |
| ------ | -------------------------------------------------------------------------------------------- |
| When   | always; while a trigger holds; for some beats after an event                                 |
| Price  | beats before it lands, and beats after                                                       |
| Whom   | self, an ally, one foe, the foes beside him, everyone in reach, a patch of ground            |
| What   | damage, beats taken or given, a move, a status                                               |
| Lasts  | at once; some beats, actions of the bearer's, blows taken or blows dealt; until an event     |
| Form   | a fixed amount for each event, or a share                                                    |
| Vector | what it is, for interceptors (X149): point, edge, blunt, poison, fire; melee, ranged, area   |
| Opens  | nothing, or a state that another skill's trigger reads                                       |

Most combinations are pointless. One earns a slot by answering a question the others leave, so the
table is for finding gaps and near-duplicates, not for filling in. The defenses, sorted by it, are
four kinds:

| Kind     | Does                                    | Opens       | Skills              |
| -------- | --------------------------------------- | ----------- | ------------------- |
| Soften   | Takes part off the blows of a beat      | the counter | Guard, Parry, Block |
| Avoid    | Takes all off, then has to recover      | nothing yet | Dodge               |
| Delay    | Takes the foe's beats, so no blow lands | nothing     | Slam, Snap Shot     |
| Displace | Moves the foe out of line               | varies      | Shove               |

Within a kind, skills differ by which blows they meet (one foe's or all, light or heavy), how much
they take off, how long they last and what they open. Avoid opening something of its own, a blow
from behind say, would make it the other half of Guard and riposte.

- **Form decides whom a skill answers.** A fixed amount for each event favors foes who hit often and
  lightly, a share those who hit hard (What the prototype found, Weaken). Thorns, damage back for
  each blow taken, kills rats; a share of each blow sent back would kill brutes. A fixed amount is
  also a cliff, where it reaches a common blow.
- **What a status counts in changes which actions are good.** A poison ticking each beat treats a
  Thrust and two Cuts alike; one ticking each action spares the Thrust.
- **A vector lets a defense be partial.** Armor that stops a broadsword but not poison or an ice
  storm is an interceptor matching edge, with nothing more to build.

### Playing with the clock

Proposed. The clock is what Panoply's combat has that others lack, and the films stage their fights
to music, so skills on the clock are worth seeking. A beat passes for every foe at once, so a skill
on it multiplies everything, as Quicken showed one beat to be worth a slot, and is priced as such.

- **Accelerando:** tempo built up by investment. A run of actions meeting a condition (none hit,
  each answering a blow, or the same kind again) builds a count; at each threshold the hero gains a
  beat in some actions, and a blow taken lets it fall back. The build-up is the price, so it pays in
  long fights, as a bleed does. Its payoff must be felt: a beat no foe counts, given unasked, went
  unfelt, and the same beats at fixed places, shown ahead, were planned around (What the prototype
  found, the time signature). A flourish lit in a slot is the other way, a choice of moment. Names
  in [talents.md](talents.md): Find the Beat → Skip a Beat → Never Miss a Beat, or Going Through the
  Motions.
- **Its mirror slows the foes:** each wind-up a beat longer, for some blows (Serve Time).
- **Whole beats only** (D200): a threshold gives a beat, never a tenth of one.

## Basic skills

Each weapon class, and bare hands, brings four skills, which fill the first slots of its set until
the player chooses otherwise (D219). Dodge is the hero's own, the same with any weapon, and has a
slot and a key apart.

- **The attack**, priced at a beat.
- **The special**, which costs more beats, some of them before it lands, when the enemies may
  strike, so it can be interrupted as theirs can.
- **Parry**, the same 70% with every weapon, the one defense the others are balanced around.
- **The counter**, for a beat after a parry, on the foe who struck. It keeps the guard up, as
  Riposte does, and is where the weapons' defenses differ.

Parry and the counter are separate slots, since with a foe open the player may still parry: when two
foes strike on consecutive beats, countering the first gives up the opening on the second, who may
be the one worth hitting.

A basic skill asks only about this beat and the next, so that it can become a reflex, as Dodge did
and Sidestep did not. One that asks the player to look further is advanced, and pays enough more to
be worth the thought.

**Thrust** is built: two beats, landing for 25 as they end, from up to 2 m. A blow marked heavy, as
Overhead is, that lands undefended first interrupts it, even on the beat it would land, since foes
strike first. The beats spent are lost and the rest are not. Its clip plays at the speed that has it
connect on that beat, where other swings start on theirs.

Each class has its own way to use a free beat. The sword's skills are played and measured; the rest
are candidates, their numbers guesses (PAN236a).

| Class           | Way               | Attack   | Special | Counter |
| --------------- | ----------------- | -------- | ------- | ------- |
| Sword           | Wait for openings | Cut, 10  | Thrust  | Riposte |
| Battleaxe       | Kill              | Chop, 8  | Hew     | Hook    |
| Mace, warhammer | Disrupt           | Bash, 10 | Slam    | Sunder  |

| Skill   | Does                                                       |
| ------- | ---------------------------------------------------------- |
| Thrust  | 25 over 2 beats                                            |
| Hew     | 35 over 2 beats, ignoring a guard                          |
| Slam    | 15 over 2 beats; the foe starts his wind-up over           |
| Riposte | 20                                                         |
| Hook    | Drags the foe's weapon down; the next hit on him is harder |
| Sunder  | The foe takes more from later hits, and it stacks          |

- **The axe and the hammer** both carry their weight at the head. The axe spends it on damage at one
  point, and its weak Chop has the player looking for two free beats; the hammer spends it on the
  foe's time.
- **Likely too strong:** Slam, since putting off the blow that is coming was among the best effects
  measured (What the prototype found), and Hook followed by Hew.
- **The battleaxe takes both hands,** being long in the handle, so it has no off hand (X247).
- **The staff and bare hands wait.** The staff's would be Sweep, for a crowd, and Shove, which needs
  displacement (PAN170e). Bare hands keep Punch, Guard and Riposte until they have a special.
- **The dagger is no class.** It lacks the reach, and may not read at the camera's 20 m, as a
  rapier's thin blade did not. In the main hand it is a tool; in the off hand, a main-gauche (X247).

### Tools and weapons

What a weapon is has three layers:

- **Its class gives the skills.** A tool has only an attack and Parry: a woodsman's axe, a smithing
  hammer, a pickaxe, a kitchen knife. With Dodge, that is the bar of the prototype's first findings,
  enough for early fights. A tool uses its class's set, the skills it lacks dimmed.
- **Its grade gives the numbers,** in two or three steps: a pot-metal sword, a rusty one and a good
  broadsword have the same four skills.
- **Its kind, for a few, lends a variant** ([learned-skills.md](learned-skills.md), Variants of
  basic skills): with a cutlass or a sabre in hand the hero can use Crescent Cut, which hits each
  foe in an arc in front. The slot it takes is its price, and it is balanced against the skill it
  would replace, here Thrust. A name earns one if someone would keep the weapon over a better-graded
  plain one; otherwise it is only a name.

Grades rank and kinds do not, so a plain cutlass found after a fine broadsword is still a find,
where one more broadsword would be junk. Proposed: a smith raises a weapon's grade, so that grade
does not decide which one the player keeps.

The first real weapon fills two more slots, so the bar grows from gear before talents: the farmhand
becomes a fighter. A tool still serves against a wolf, and is what villagers and bandits carry,
which tells the player whom they face. Open: the staff is both a tool and a weapon; the plain staff
could be the tool, and the orbed one is a mage's.

### The bow

A bow is for a foe who cannot reach the hero: an opener before the lines meet, a shot while a
follower tanks, or one at the healer or hype man waiting outside the circle. It has a slot of its
own among the hero's equipment and no basic skills (D207).

- **Shoot is a prepared skill,** which any weapon's set may hold, dark while the ranged slot is
  empty. The bow has no set of its own, and using it does not change the bar.
- **The skill used last decides what is in hand.** Shoot brings out the bow, and any melee skill the
  melee weapon, at no price in beats. So nobody parries with a bow: Parry draws the sword.
- **Any blow taken undefended interrupts it,** where only a heavy one interrupts Thrust. It winds up
  for some beats, so a foe in reach usually spoils it, with no rule about distance. In a gap between
  slow blows it can be done, and Thrust should be the better choice.
- **It hurts a henchman badly and kills only the weak,** or those already hurt. One foe fewer is
  worth so much (What the prototype found) that an opener sure to kill would be on every bar.
- **Arrows are not counted.** The slot and the beats are its price.
- **Its other shots** are prepared skills too, or variants of Shoot: Aimed Shot, which hits far
  harder; Snap Shot, which spoils a wind-up for little damage; and Pinning Shot, which holds the foe
  in place for less damage.

### Notes

- **Cost to build.** The Quaternius packs (D197) have clips for the sword, bare hands and the bow
  (PAN186 says what they lack). Shove and Throw need displacement (PAN170e). Shove has a dramatic
  clip of its own, and shares with the bump of walking into someone (D102) at most the controller's
  sweep of the actor pushed.
- **Aimed Shot's close-up**, down the arrow's shaft to the archer's eye in bullet time, is kept for
  a shot that kills or turns the fight, as time scale follows significance, if it survives the
  overhead camera at all.
- **Upgrades.** A trainer teaches a variant of a basic skill (a low Thrust that slows), a choice for
  its slot rather than a pure gain. A talent modifies whichever is there: after a parry, the next
  hard hit has no wind-up.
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
until something restores it.

**What is balanced is a run of fights,** not each fight alone: the way to a lair may hold four set
encounters, each taking a little more from the hero, with little to restore it between them. So how
well a fight is won matters, not only whether. A parry, which still lets part of a blow through, is
paid for later; a potion drunk now is one fewer for the lair. Dying is no cure: the hero comes back
with little health, and the encounters he has cleared stay cleared (R97).

- **Each fight is tuned alone, by the health it costs,** and a run's price is the sum. The hero's
  health is that sum for the run he should manage, with room for play worse than the bot's.
- **His health grows with him.** A new hero has enough for about one fight, 50 in the prototype, so
  that each is dangerous by itself; a late one has enough for a run of four or five. More health is
  going farther.
- **He comes back from death with a new hero's health,** enough for about one fight.

What restores health:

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
- **A fight can last no longer than the hero's health divided by what he loses each beat.** A boss
  with more health than he can cut through in that time is unfair. The loss is small: against lone
  foes of 200 health, the searching bot lost 0.4 to 0.9 of its 50 each beat. So a small heal that
  never runs out, such as life steal, can outpace it and leave the fight without end. Every heal has
  a limit: a total, a count or a supply.
- **A potion heals over some beats, and another replaces it,** not adding to it, so a fight has room
  for its length divided by a potion's.
- **Potions are limited by supply:** a shop has few, and more means gathering ingredients for the
  alchemist (X258). They are insurance, bought with the player's time. A boss is just winnable
  without them by perfect play, winds and fortune cards counted, and an ordinary player may need as
  many as the fight has room for.
- **Eating is a row's action in the inventory,** as reading is, and what it is doing shows as a
  status on the portrait.

Open: what eating does; healing, as above, is one candidate (X270). Whether leaving a run half done,
to sleep and walk back, is too easy. And whether potions drunk in a lost fight come back: if not,
those who most need the insurance pay for it at every try.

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
- **Never by color alone.** Whatever a color says, a shape, a size, a brightness or a motion says
  too, for players who do not see the color.
- **Never by the pointer alone.** A console or a phone has no hover, so whatever hovering shows has
  another way to be asked for, or shows unasked (X252).
- **Exact on demand.** The scene stays cinematic; numbers are the action bar's, when the player
  asks. Marks over the foes who would strike during a hovered action were built and taken out: the
  author, playing by the keys, never saw them.
- **Health is the exception:** a bar of liquid over each of the engaged and the wounded, with no
  number, bright at a blow and quiet at rest (D192). How badly someone is hurt is read too often,
  and too exactly, for a limp or a stagger to carry.
- **Tested by a stranger.** The simulator cannot judge readability. A staged screenshot shown to
  someone who does not know the rules: who strikes next, and which of the hero's moves is cheap now?
  If the picture answers, the channels work.

How effects are built is [particles.md](particles.md)'s.

### Wind-ups

What a wind-up must say, and what says it:

| Fact                | Told by                                               |
| ------------------- | ----------------------------------------------------- |
| How many beats left | Orbs over the foe's head                              |
| A blow is coming    | The last orb's glow; posture                          |
| How dangerous it is | How many orbs the arc has, lit or not                 |
| What kind it is     | A blow, by posture; a special action, by an icon      |

- **The orbs** are an arc above the health bar, one a beat, centered on it: glass, with a specular
  highlight and light scattered inside, dark until lit. The author drew them in
  `artwork/widgets/healthbar.svg` (the lowest bar; an unlit one is over the topmost), over a thicker
  bar than the game's, so they are smaller here, about 7 px (`WindUpOrbStyle`). They do not dim with
  the bar. Cut gems, drawn there too, do not read at this size.
- **An icon for special actions only,** at the left end of the health bar (X267). A grunt's body can
  show which blow he winds up for, but what tells one spell from another is too small to see at the
  camera's distance, so the UI makes up for it. A caster's incantation could tell it too, if the
  audio can be had. The right end is for a status (Statuses on foes, below).
- **An orb flashes once as it lights,** then holds steady, to be counted. Two lit by one action
  flash in turn.
- **The arc is full when the next beat strikes:** an orb lights for each beat counted, and one more,
  so the player choosing sees a blow about to land as full (What the prototype found). The last orb
  is the size of the others, which keeps the arc symmetrical, but lights amber where they are blue,
  with a glow around it, so that color is not alone in telling it. The glow pulses slowly, and
  flashes brightest as the blow lands.
- **The longer the wind-up, the more dangerous the action.** The author plays by it: of a blow of 2
  beats and one of 5, he parries the first and saves Dodge for the second. So a foe's moves keep to
  it, and unlit orbs must be easy to count too. A move that breaks it is a trick, with a tell of its
  own.
- **No mark for a heavy blow.** The most dangerous action may be no blow at all, but an area attack
  or a curse, so heavy or light would say too little. What the player may need is its kind, which
  decides what answers it.
- **Posture,** an idea not tried: play the attack's clip to its drawn-back pose, hold it while the
  beats are counted, and release it on the strike. It takes one number per clip, where to hold, and
  clips whose drawn-back pose reads from the camera.
- **No ring on the ground** under an enemy, where targeting rings stack. No signal may rest on
  telling small colored marks apart.

Open: whether posture reads at the camera's distance; how a swarm's shared warning looks; whether a
blow about to land needs a sound, and whether that is the foe's own (a grunt, a drawn breath) or a
prompt; and, if a full arc is missed in play, a bright outline around the health bar, outside its
black one.

### Statuses on foes

Only the mark for open is built (`foe_mark.rs`). The field shows only what changes the player's next
action, and the target's portrait shows everything ([portraits.md](portraits.md), Statuses). Another
foe's are a Tab away, at no cost in beats.

| State              | Told on the field by                                          |
| ------------------ | ------------------------------------------------------------- |
| Open               | A mark at the right end of the health bar                     |
| Stunned, slowed    | The orbs: the count stands still, or orbs are added           |
| Sprawling, netted  | The body                                                      |
| Poisoned, bleeding | The health bar's liquid, by its motion as well as its color   |
| Sundered           | A mark in the same place, a broken shield                     |
| Weakened           | Nothing, unless play shows that it is needed sooner           |

- **One mark at most,** at the right end of the bar, the status of highest priority, since a row of
  them would cover the foe beside him. Two at once are rare, most marks being left by the weapon in
  hand. Open comes before sundered, which lasts longer and shows again once the opening closes.
- **The hero's own statuses are not marked on a foe.** One that strengthens an attack, such as a
  ramp built by striking without pause, shows as pips on that attack's slot, and beside his
  portrait.
- **The mark for open** is a dagger striking a burst (`artwork/icons/effects.svg`), which says what
  can be done to him, not what is wrong with him, as sundered's broken shield does. It appears as
  the slot that needs the opening lights. The slot has no mark of its own: its lighting is far
  plainer, and a badge covered its icon.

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
