# Items

What an item is, where it lives, and the aspects it composes. How items change an actor's stats is
[stats.md](stats.md)'s.

## Definitions and entries

An item type is an exemplar of kind `Item`, so a family inherits aspects through `extends`, and an
item composes the aspects scenery does, as a carried note has a sign's `Writing` and `Readable`
(D157). Its entries share its definition: they read through it, inheriting nothing
([Exemplars.md](Exemplars.md), Aspects).

- **The definition** is an entity spawned once per item exemplar, the first time anything refers to
  it, and kept by exemplar path, marked `ItemDefinition`. It holds the config of its resolved
  aspects and no state; a reloaded exemplar updates it through `UpdateAspects`, and every entry sees
  the change. `ItemDefinition` is a disabling component, so a query that does not name it never
  finds a definition: a system acting on weapons finds the weapons held, not what they share.
- **An entry** is an entity holding one stack: `ItemType(definition)`, its `StackCount` (one, for
  an item that cannot stack, so every entry has the same shape), and the state
  components of the definition's scripted aspects, which attach to each entry rather than to the
  definition. A save keeps an entry as its exemplar's key, its count and its state; its config is
  never copied, so a dozen actors carrying a silver coin hold a dozen small entries, not a dozen
  copies of the coin's aspects, and splitting a stack clones none (D174).
- **A container's contents** are a relation: `ContainedBy(container)` on each entry, `Contents` on
  the container, with `linked_spawn`, so the contents go with the container. Moving an item retargets
  the relation. An item in the world is in a container too, a pile if nothing else: the pile is the
  world entity, and an entry has no transform.
- **Inside a script, `self` is the entry.** An accessor read on an entry finds the component on the
  entry, else on its definition, so a script reads config and state as it does on scenery. A write
  goes to the entry, since only state is written.
- **Native code reads config on the definition**, hopping from `ItemType`, as the `read` command
  finds a carried note's `Writing`. If that hop is ever measured to cost, hot config is cached on
  the entry and refreshed where the definition resolves.

### Stacks

- An item stacks only if it has the `Stackable` aspect, which sets the most a stack holds; without
  it, every entry holds one. A stack never holds state, so an item that is `Stackable` and has an
  aspect declaring state is an error, logged as its definition resolves, and holds one per entry.
- Adding merges into entries of the same exemplar until each is full, then spawns entries for the
  rest. Removing drains entries of that exemplar, emptied ones despawning.
- Scripts reach items through `has_item(holder, item)`, `give_item(holder, item, count)` and
  `take_item(holder, item, count)`, which match the exemplar's path exactly: a `BattleAxe` that
  extends `Axe` is not an `Axe`. An item given while its definition is still loading waits for it;
  too few to take, and it takes what there is, with a warning.
- A reloaded exemplar can invalidate entries: a smaller stack size, or `Stackable` gone. Entries
  over the new size split, entries that may no longer stack split into ones, and each split is
  logged.

## Categories

A category is a catalog entry (D90): its name, its order in the inventory, its icon, the sound an
item makes moving into or out of the player's inventory, and whether the player may dispose of its
items. An item's `Item` aspect names its category. Its own sound is an aspect, `ItemSound`, which
overrides the category's, so every item makes a sound while its own are few, and foley is curated
one item at a time. The inventory lists items by category, then by name; an entry has no position of
its own. Each entry is a row, its icon, name and count; where its description and buttons show is
[character-menu.md](character-menu.md)'s.

- An item's interactions show as buttons: a book shows Read because it is `Readable`, not because of
  its category, so a readable item in any category shows it. Performed from the inventory, an
  interaction acts on the entry, and the reader it opens shows over the inventory, which it returns
  to.
- Currency is an item, not a stat as some games make it, so a coin moves between containers as any
  item does. Panels outside the inventory, a shop's, show the count held (X205).

### Quest items

Quest items are a category the player may not dispose of: not sold, dropped or destroyed, which
would break their quest. Scripts are not bound by it. A quest spawns its items straight into an
inventory and destroys them when they are handed in, rather than moving them from the giver's, so
most live shorter than their quest; the exception is an item whose finding starts the quest.

## Aspects

An aspect that native systems read is native; behavior over it is a scripted aspect requiring it, as
`ManualDoor` requires `Door` (D105).

| Aspect | Kind | Holds |
| --- | --- | --- |
| `Item` | native | category, icon, description |
| `Stackable` | native | most per stack |
| `ItemSound` | native | the sound moving into or out of an inventory |
| `StrikeSound` | native | the sound of a blow with it landing on somebody |
| `ItemModel` | native | the model, wielded or in a pile |
| `EquipSlot` | native | the bone it is held at (R14), and another slot it takes up, as a broom takes both hands |
| `Weapon` | native | class, damage, speed, reach, damage type |
| `Armor` | native | what it covers, absorption by damage type |
| `Writing` | native | what it says (D157) |
| `Readable` | scripted | `read`, for fixtures and items (D157) |

- `Weapon`'s and `Armor`'s numbers are native because combat resolution, the action bar's constant
  actions, AI scoring and the headless simulator ([combat.md](combat.md), The action bar) read them
  without running scripts. What a weapon does with them is a scripted aspect requiring `Weapon`:
  `MeleeWeapon`'s `on hit(wielder, target)` queues the damage from `Weapon`'s numbers and the
  wielder's stats, and a special blade is another scripted aspect requiring `Weapon`. Armor's
  `on struck` is an interceptor, shaped by X149.
- An item's hooks take the actor as a parameter (`wielder`, `wearer`), since an entry has no
  transform or stats of its own. They are entries in the host's hook table ([saga.md](saga.md),
  Aspects; PAN104d).
- An interceptor takes its event, a struct holding everything about the hit as Bevy's observers and
  faery's damage pipeline pass one, by value, and returns it rewritten, rather than changing it in
  place: SAGA has no mutable parameters, since a host struct is a value copied into stack slots.
  Where the event comes from is X149's mechanism.
- An item changes its holder's stats through modifiers it declares, never by hooks that apply a bonus
  on equip and undo it on unequip ([stats.md](stats.md)).
- An item's interactions are offered on its entry in the inventory. A consumable's effect uses
  itself up through a host command acting on the entry it was invoked on (`consume(self)`).

## Equipment

What an actor has equipped is in its inventory, marked by a component on the entry,
`Equipped(slot)`, not by a second relation: two relations with `linked_spawn` would despawn the
entry twice (D175). The actor finds its equipment by filtering its `Contents`, and so does the
combat pipeline (X149). Only the player and followers equip from an inventory; other NPCs wield
`WieldedItems` (D152).

## Starting contents

What an actor, fixture or wall holds as it spawns is its `StartingContents`, a native aspect: a
count of each item, by the item exemplar's path. An instance's replaces its exemplar's whole, as any
aspect's does ([Exemplars.md](Exemplars.md), Config and state), so an instance cannot add one coin
to what its exemplar holds. As the container spawns, its `Contents` fill from them once every item
they name has resolved. Changed, as an editor edit changes them, they replace what the container
holds; reattached unchanged, as any edit to its other aspects reattaches them, they leave what play
changed. In the editor, the aspect's row opens a dialog of every item under its category, each with
a count.

## Not carried over

From faery's item fields: weight, until a carrying limit (X207); price and currency, until barter
(X205); and `gostage`, which is the effect of the note's `Readable`, not an item field. Loot
tables are X204, and dropping an item into a pile X206.

## Saving

A container's contents save in its precinct's chunk ([save-games.md](save-games.md)), whole, and
only when they differ from its authored contents, so a container nothing was taken from or given to
writes nothing, and most inventories never reach a save. Authored contents are its
`StartingContents` (Starting contents, below).

- **An entry is a tuple,** `[type, count]`, or `[type, count, extras]` when it has more. `type`
  indexes the chunk's table of item exemplar paths, written once per chunk as a precinct's
  `scenery_types` is, so a stack of 340 coins is five bytes. `extras` is a map by name, which grows
  as save-games.md's entries do: `state`, each scripted aspect's state fields by name, only for an
  aspect whose state differs from its authored value; later `equipped`, the slot (PAN182).
- **Never saved:** definitions, config and entity ids.
- **Restoring** spawns each entry with its saved count and state, merging none, whether or not its
  definition has resolved: state waits on the entry until the definition can read it, and the
  definition then gives the entry only the state it lacks, so the saved state stands. An entry
  whose index the table does not hold is logged and left out.
