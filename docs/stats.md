# Stats

An actor's numbers (max health, fire resistance, speed), what changes them, and how much of them is
content. Its neighbors: statuses (below), X53's skill trees, X148's adjectives, X149's interceptors,
D127's commands, the ice storm in [saga.md](saga.md), and `Health`, which splits a base max from an
effective one. Nothing here is built but `Health`.

## Compute, never apply

An effective stat is never a running total. It is computed: the base, plus every modifier from every
source that exists now. Unequipping an item or a status expiring is a source going away, and the next
computation leaves it out, so nothing is undone and nothing can be left behind. Hooks that add a
bonus on equip and subtract it on unequip make every way of losing an item a path that must undo
it.

- **A modifier** is `{ stat, op, amount, when? }`, `when` a formula (`isWielding(Sword)`).
- **A source** is anything related to the actor that declares modifiers: an applied status
  (`StatusOf`, Statuses), an adjective (X148), an equipped item ([items.md](items.md), Equipment),
  whose modifiers its definition holds, and later an area ([combat.md](combat.md), Areas) or a
  talent. Each declares them in the same native component.
- **Recomputing** is per actor, marked as its inventory, statuses or equipment change, a base value
  changes, or a `when` changes its value. An actor has tens of stats and tens of modifiers, so
  recomputing all of them is cheaper to get right than tracking which changed.
- **How modifiers combine** is open. Summed: (base + Σ add) × (1 + Σ multiply), then clamped, in
  any order, so a change in one source is one subtraction and one addition. Composed:
  `effective = A(B(C(base)))`, each source a reactive function of the stats below it, so a source
  can do anything a formula can (cap, convert, swap), but the order of sources matters and must be
  defined, and a change in `C` recomputes `B` and `A`, which a memo stops only when a layer's output
  is unchanged.

This is Unreal's Gameplay Ability System: attributes with a base and a current value, effects that
carry modifiers, and an aggregator that computes the current value from the effects active. GAS
declares its attributes in C++; here they are content.

## Stats as content

Which stats exist is content, not Rust ([goals.md](goals.md), Data over code).

- A stat is declared with its name, its default base and its clamp, and may be derived, a formula
  over other stats (`10 + 2 * vigor`), a cell recomputed as they change and checked for cycles as it
  loads. Damage types are content too, each naming the stat that resists it.
- Native code knows a stat only through a binding: locomotion's speed, `Health`'s max, the
  absorption interceptor's resistance. A ruleset maps each binding to a stat, and one missing a
  binding the host requires fails to load, naming it. Every other stat exists only for formulas: Rust
  never says "fire resistance", only "the damage type's resistance stat".

## Statuses

A status's definition is a catalog entry (D90): its name and icon, for the bar that shows the
player's statuses; its modifiers, duration (or none, where an action ends it, as Get Up ends
Sprawling), stacking, and its tint or particles. An applied status is an entity related to its actor
(Bevy's relationships, `StatusOf` and `Statuses`, with `linked_spawn`), so two casters' poisons
stack apart, each with its source, expiry deadline and stack count, and components of its own carry
what only some statuses need (damage over time on X147's tick, a tint), which systems query; a
status that guards or weakens carries interceptors (D204). It is not an aspect attached for a while:
aspects are authored makeup, one of each kind, and attaching one changes the archetype. A status
that changes behavior does it through the stats and flags goals read (fear raises the flee
threshold, a stun suspends goals), as adjectives do (X148). Given up: a list component on the actor,
which saves as one value but changes whole with any status; PAN82 saves an actor's statuses with it,
adjectives included. Built so far (`applied_status.rs`): Guard's and Dodge's, which last by the beat
or until a blow, with interceptors, and with no icon (PAN254a), modifiers or stacking.

**A tick is a beat.** Not built yet (PAN254a). A status counts ticks, and does not know whether its
bearer is in a fight. In combat each beat that passes is a tick, so none passes while the player
thinks; out of combat ticks pass in real time, one every `beat_secs`. A status that harms or heals
does so every tick or every so many, and that interval is what parts a fast poison, over in seconds
and felt within a fight, from a slow one, which gives the player minutes to go and find an antidote.

## Resistances

Proposed; X149 builds them. A resistance takes a share of the damage of one type, in named steps
rather than percentages: vulnerable takes double, resistant half, immune none.

- **Not a fixed amount.** No one amount suits both a poison's tick of 1 and a blast of 40: what is
  felt against the blast stops the poison altogether, the cliff the prototype found
  ([combat.md](combat.md), What the prototype found, Weaken). Immunity to whatever is weak enough is
  the same cliff, and slow poisons and burning are weak by nature.
- **Not by chance.** The player counts beats and plans on known damage.
- **Sources do not add up:** the strongest counts, so that no pile of rings makes anyone immune.
  Given up: loot that is a little better than the last.
- **Of a poison it halves the harm,** not the time, which would also shorten the search for an
  antidote. Health is not a whole number, so half of a tick of 1 needs no rounding.
- **A creature resists only what the player has another answer to,** or the fight is longer and no
  harder; and its looks should say so, as a skeleton's do of a sword and a mace.
- **The player's would be temporary at first,** a draught taken for the fight ahead, which is a
  choice each time, where a permanent one is made once. Whether there are permanent ones is open.

## Open

- **A catalog kind, or an aspect.** Stats could be catalog entries held in a native array on the
  actor, or fields of a scripted aspect (`aspect Vitals { #[stat] max: f32 = 20.0, state current:
  f32 }`), which SAGA already declares, edits and saves. For the aspect: `#[stat]`, a field
  attribute the host registers, makes an accessor read return the base with its modifiers; it would
  be the first attribute with meaning beyond the editor. A modifier names `Vitals.max`, checked
  against the declaration as it loads.
- **Whether native code reads health at all.** If health is a scripted field, native code reaches it
  only through formulas bound in assets and host commands:
  - the portrait's health bar binds a formula, `self.vitals.current / self.vitals.max`, as an
    animation's `when` binds a native field to script state (D116);
  - `damage()` stays a command that interceptors rewrite (X149), and the last step is a hook on the
    target, `on damaged(amount) { current -= amount }`, so the aspect applies its own damage and
    native code never writes a script's field (D105);
  - at zero, the hook calls `die(self)`, and native code plays the dying clip and leaves the circle;
  - AI thresholds and the simulator read stats through formulas already.

  Unknown: the cost of the bound formulas in a crowded fight, and whether `#[stat]` is the
  mechanism. Settled when combat needs a second stat.
- Whether a stat's base changes in play (levelling), and so is saved, or only its modifiers do.
