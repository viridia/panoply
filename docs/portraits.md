# Portraits

Close views of the player, the followers and the actor the player is dealing with, each a figure in
an art nouveau halo, as in Mucha's posters. How a portrait's figure is drawn is D165; this document
owns how it is framed and laid out.

## Layout

- The player's portrait stands in the top left corner, turned toward the middle.
- The followers' stand in a column below it.
- The targeted actor's stands in the top right corner, turned toward the middle.

Portraits are sized for the smallest supported window (D167): the face must read there, and the
halos must leave the playfield clear. They show only while the player is in control: a cut scene
hides them all for as long as it runs.

## Targeting

The top right portrait is the target's. The player has at most one target, an actor:

- **Set** by an actor's interactions, by clicking an actor out of reach of them, by starting a
  conversation (the target is the speaker), by Tab and Shift-Tab, which go clockwise and
  counterclockwise round the player through the combatants in range, the nearest first, and by being
  hit while there is no target (the target is the attacker).
- **Passed on** when the target dies in a fight: the nearest foe still engaged is the next, a moment
  after the fall is seen to begin (`TargetStyle`). An attack pressed before then is refused, not
  turned on him, since a new target may call for other tactics.
- **Cleared** when the target dies with no other foe engaged, despawns, leaves the realm or goes out
  of range, when the player presses Esc, or when a conversation with it ends, unless it has turned
  on the player.

A sound plays at each change of target.

What targets is the interaction's to decide, in its script (D195): a click or E performs an actor's
first interaction offered. A safe one acts at once, as Talk does. One that harms takes two steps, so
a stray press starts no fight: a combatant offers Target until it is the target (`targeted(self)`,
`target(self)`), then Attack. A click on an actor out of reach, or on one offering nothing, only
targets it, unless it is the target already and can be attacked (D212), so it always shows a
portrait and name: an actor with nothing to say reads as a person with nothing to say, not as a
click that failed. A target that is not friendly is marked by a reticle on the ground.

## Target ring

The reticle conveys slow urgency: a measured, building tension rather than alarm. It is drawn
procedurally by one shader on a quad lying on the ground, in layers, whose values are in
`artwork/vfx/target-rings.json` (the [Target Ring
Bench](https://claude.ai/artifact/Pf21d7v63MpmqVhqGWgfX3), which draws them over a screenshot from
play, reads and writes that form):

- **Dial:** a band, ticks overlapping it, and segmented arcs inside it, the ticks and arcs turning
  slowly in opposite directions.
- **Lock,** when a target is set: the ring closes in from well outside the target, unwinding as it
  comes, overshoots slightly, settles and flares.
- **Pulse:** a heartbeat, slow, with a sharp rise and a long fall, and a weaker second beat just
  after the first.
- **Ripples:** on each beat a thin ring starts outside the dial and shrinks toward the target,
  fading: motion inward reads as closing in.
- **Countdown:** as the player closes on the target, the beat quickens and the ring tightens and
  brightens, so the tension builds rather than loops.
- **Release,** when the target is cleared: the ring opens out and fades.
- **Shadow pool:** the ground darkened under the ring, for contrast.

Its colour is yellow. It is quiet at rest, its intensity spent on the lock.

Each follower will have a ring of their own, to show which enemy each is attacking. Those rings are
quieter: no pulse, no ripples, a short lock. Each is a segmented ring with its own segment count,
turning rate and colour, and the rings nest without overlapping, sized by the follower's offensive
power, from Darvi's, the smallest, to Teliander's, the largest; the player's is outside them all.
The two mages add a shape: an orange triangle for Lydia, and a violet nine-pointed star for
Teliander.

Where the scene hides the ring, a rise in the ground, foliage or the target's legs, it is drawn
again fainter, as editor overlays' underlay is (`panoply_overlays`): two passes with opposite depth
tests. The ground poking through the quad then dims the ring rather than cutting it.

## Composition

A portrait is four layers, back to front:

1. **The halo:** a plain outer rim, a band of dense scrollwork, and a disc behind the head.
2. **The figure,** masked to the scrollwork band's outer edge, so that it never crosses the rim.
3. **The nameplate,** a ribbon across the figure's foot, hiding where the figure is cut.
4. **The health gauge,** on the rim behind the head.

The figure is cut at the bottom and never at the top; the head may cross the scrollwork. The camera
aims at the `head` bone and stands far enough back to leave the nameplate room below the face. Each
species has its own framing (the `PortraitFraming` aspect), since its head joint, head size and
stance differ: a new species' model is not done until its portrait is framed. In scenery mode the
Show menu's Portraits shows the selected actor's, drawn again as its framing changes.

The halo is busy and understated at once: its detail is in line, in close values, held by firm
contours, so that it reads as one band at the size it is shown, and the disc behind the face stays
calm.

## Art

The frame's art is in `assets/widgets/`, drawn in Inkscape and exported as PNG:

- `portrait-halo-<scheme>.png`, one per color scheme, by who the actor is to the player: `tan` for
  the player, `bronze` for followers, `silver` for neutrals, and for enemies one of three by kind of
  monster: `slate`, `slate-crimson` and `slate-lime`. Until combat gives actors sides, an enemy is
  an actor that is not friendly (D168). Each halo is lit from the top middle of the screen, so it is
  drawn for its side, the player's and the followers' for the left and the rest for the right, and
  never mirrored.
- `portrait-mask.png`, whose alpha is the figure's mask, centered on the halo as drawn.
- `portrait-nameplate.png`, and `portrait-nameplate-tall.png` for a name on two lines.
- `healthgauge-border.png`, the gauge's border, whose blue is its metal's lightness: the gauge
  recolors it with the metal of its style.

The figure is shown through `PortraitMaskMaterial` (`panoply_render`), which multiplies its alpha
by the mask's.

## Health gauge

A round glass vessel set into the halo behind the head, its liquid's level the actor's health. It
reads the actor's `HealthMeter`, so it moves in time with the bar over the actor (combat.md,
Signals), but its colors are its own. The liquid is three layers of sine waves, each sliding at its
own rate, over a background of deep dark red, almost black:

- **Far:** a little lighter than the background, as if lost in haze.
- **Middle:** bright salmon.
- **Front:** pale arterial blood, between the other two in brightness.

The front is the health and drops at once on a blow; the two behind it are the loss, which holds for
a moment and drains, so a blow opens a band of bright salmon above the front. A blow also rocks the
surfaces about the glass's middle and makes the waves taller for a moment. At full health the liquid
stops short of the top, so its waves still show; with the last of the health left, a little still
shows at the bottom; and only the dead's glass is empty. Its values are in `HealthGaugeStyle`, tuned
on the [Health Gauge Bench](https://claude.ai/artifact/VkYuskztrp89731FK8rtWy), which draws it on
portraits from play.

Proposed, for an absorb ([combat.md](combat.md), Conventions that are mechanics): a band of another
color resting on the health, as thick as the absorb is large. Where there is no room above the
health, the band's top stops at the full line and it lies over the red, translucent, so that the
health's surface still shows through. A loss opens above the band. Its waves are calmer than the
health's, so that color is not the only cue, and it is not gold, which is pride's (X233); a pale,
cold blue is the first to try.

## Statuses

Proposed. The statuses on the player and on the target are icons beside their portraits, in two rows
that run toward the middle of the screen: buffs above, debuffs below, each kind with a frame of its
own shape, so that color is not alone in telling them apart. The other foes' are not shown in full:
what matters at once shows on the field ([combat.md](combat.md), Statuses on foes). Given up: a
small portrait for each engaged foe, since like foes have like portraits, and nothing would say
whose is whose.

## Names

The nameplate holds the actor's display name, the nearest up its exemplar chain, in the game UI's
font on one line. A name too long for the ribbon is squeezed horizontally, down to 70% of its width.
A name that still does not fit goes on two lines, on a taller ribbon whose top is where the other's
is, so that it grows away from the face.

## Open

- **The enemies' schemes:** which kinds of monster take which slate, and where an actor's kind is
  written; faction, if shown, as an emblem on the nameplate.
- **The nameplate:** one design for all, or one per scheme.
- **The target ring's timing:** the lock's flare lands on the first beat, so the two stack. Either
  the flare is the first beat, or the ring holds still for a moment after it before the beat starts.
  The thin ring the lock sends outward may go.
- **The target ring and telegraphs:** the ring dims while the target winds up an attack, so the
  wind-up owns the screen.
- **The target ring's size:** the target's footprint plus each ring's offset, so the rings suit a
  large creature as they do a kreekin. Checked in play, on a 1080p display too: the followers'
  rings, 2 to 3 cm apart, and their thin lines; whether a ring reads as around one enemy when
  another stands close; the underlay through the target's legs.
- **The followers' rings in the values:** Teliander's arcs fall inside Lydia's ring and his band
  between the player's arcs and band, and Javier's ring is inside Shekku's; Javier's blue is at full
  intensity, where a lighter blue would need less. They need followers that choose targets.
