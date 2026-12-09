# Portraits

Close views of the player, the followers and the actor the player is dealing with, each a figure in
an art nouveau halo, as in Mucha's posters. How a portrait's figure is drawn is D165; this document
owns how it is framed and laid out.

## Layout

- The player's portrait stands in the top left corner, turned toward the middle.
- The followers' stand in a column below it.
- The targeted actor's stands in the top right corner, turned toward the middle.

Portraits are sized for the smallest supported window (D167): the face must read there, and the
halos must leave the playfield clear.

## Targeting

The top right portrait is the target's. The player has at most one target, an actor:

- **Set** by clicking an actor, by starting a conversation (the target is the speaker), and by being
  hit while there is no target (the target is the attacker).
- **Cleared** when the target dies or despawns, leaves the realm or goes out of range, or the player
  presses Esc.

Every actor can be targeted, whatever its interactions, so a click on one always shows its portrait
and name: an actor with nothing to say reads as a person with nothing to say, not as a click that
failed. Clicking an actor that can be talked to also starts the conversation. Clicking one that can
be attacked only targets it; a second click, or an attack, attacks it, so a stray click starts no
fight. A target that is not friendly is marked by a reticle on the ground.

## Composition

A portrait is three layers, back to front:

1. **The halo:** a plain outer rim, a band of dense scrollwork, and a disc behind the head.
2. **The figure,** masked to the scrollwork band's outer edge, so that it never crosses the rim.
3. **The nameplate,** a ribbon across the figure's foot, hiding where the figure is cut.

The figure is cut at the bottom and never at the top; the head may cross the scrollwork. The camera
aims at the `head` bone and stands far enough back to leave the nameplate room below the face. Each
species has its own framing (PAN191), since its head joint, head size and stance differ: a new
species' model is not done until its portrait is framed.

The halo is busy and understated at once: its detail is in line, in close values, held by firm
contours, so that it reads as one band at the size it is shown, and the disc behind the face stays
calm.

## Art

The frame's art is in `assets/widgets/`, drawn in Inkscape and exported as PNG:

- `portrait-halo-<scheme>.png`, one per color scheme (`tan`, `slate`).
- `portrait-mask.png`, whose alpha is the figure's mask, centered on the halo as drawn.
- `portrait-nameplate.png`.

The figure is shown through `PortraitMaskMaterial` (`panoply_render`), which multiplies its alpha
by the mask's.

## Names

The nameplate holds the actor's display name, the nearest up its exemplar chain, in the game UI's
font on one line. A name too long for the ribbon is squeezed horizontally, down to 70% of its width.
A name that still does not fit is replaced by the exemplar's short name ("Sgt. Stone" for "Sergeant
Stone"), an optional field written where the display name is.

## Open

- **Color schemes:** the halo's colors by relationship (the player, allies, neutrals, hostiles),
  with faction shown by an emblem on the nameplate, or a scheme per faction.
- **The nameplate:** one design for all, or one per scheme.
- **The health gauge:** a vessel set into the halo behind the head, its liquid's level the health,
  in two layers of sine waves sliding at different rates: the front layer's level drops at once on a
  hit, the back layer's after a pause, so the band between them shows what was lost.
