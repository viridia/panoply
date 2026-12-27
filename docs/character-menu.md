# Character menu

The player's own screen: what the tabs are and how each is laid out. Built so far is Items alone, in
an earlier layout (PAN197); PAN272 builds this one.

## Tabs

Four, each opened from play by its key, which closes the menu again from that tab (D218). A tab is
shown once what it lists is built.

| Tab | Key | List | Detail |
| --- | --- | --- | --- |
| Items | I | entries by category, then by name, the equipped marked | description, numbers beside those of what is equipped, the item's interactions |
| Skills | K | the action bar's slots: one weapon type's six, then fortune | the skill in the slot, and what could replace it |
| Party | P | the hero, then each follower | portrait, health, stats and equipment; the hero's virtues, a follower's biography |
| Quests | L | the active, then the finished | the current hint, or else the description |

- **Skills** holds the fortune deck too, whether it is ten cards or a card for each moment
  ([combat.md](combat.md), The action bar): both are rows of slots, each with its candidates. It
  opens on the set of the weapon in hand, and the player can turn to another type's. Only skills
  that can work with the type are offered. In combat the whole tab can only be read, since skills
  are prepared before the encounter.
- **Party** is where the hero's stats are, so it has a use before there are followers.

## Not tabs

- **Talents** need the whole screen, their trees being one composed image ([virtues.md](virtues.md),
  Layout). A button in Skills opens them over the menu, as the reader opens over it (D177).
- **The map** is a screen of its own, on M (PAN165).
- **Crafting** opens at a workstation, as a chest opens its screen.
- **A journal** is the Quests tab, and biographies are in Party. Books and notes are items.

## Layout

The tabs run across the top. Under them are two panes, the list on the left, two fifths of the
width, and the detail of what is selected on the right. The frame is about 960 by 600, the same on
every tab, so its art is drawn once.

- **A click or focus selects;** hovering only highlights. Were hovering to select, crossing other
  rows on the way to a button would change the detail.
- **Buttons are in the detail,** not on the rows. Enter or a double-click on a row performs the
  first.
- **On a gamepad,** LB and RB step through the tabs.
