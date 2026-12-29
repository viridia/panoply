# Character menu

The player's own screen: what the tabs are and how each is laid out. Built so far are the tabs, with
Quests as it is here, Items in an earlier layout (PAN197) until PAN272, and the others placeholders.

## Tabs

Four, each opened from play by its key, which closes the menu again from that tab (D218).

| Tab | Key | List | Detail |
| --- | --- | --- | --- |
| Items | I | what is in the weapon slots; under them, entries by category, then by name, the equipped marked | description, numbers beside those of what is equipped, the item's interactions |
| Skills | K | the bars to fill: each weapon type's, then the fortune deck | what is on the bar, what could be, and the skill selected |
| Party | P | the hero, then each follower: portrait, name and health | portrait large, health, stats and equipment; the hero's virtues, a follower's biography |
| Quests | L | the active, then the finished | the current hint, or else the description |

- **Items** has three weapon slots, primary, secondary and ranged (D207, PAN244), shown side by side
  over the list. A melee weapon's detail offers Make primary and Make secondary.
- **Skills** has three columns: which bar is being filled, a narrow list; the bar's slots, over the
  pool of what could fill them; and the detail. The player selects a slot, then a skill from the
  pool, and the detail's button puts it there. The pool holds only what can work with the type, what
  is already on the bar dimmed and marked with its slot. The fortune deck is one more bar, its cards
  the pool, whether it is ten cards or a card for each moment ([combat.md](combat.md), The action
  bar). The tab opens on the bar of the weapon in hand, the primary's and secondary's marked. In
  combat it can only be read, since skills are prepared before the encounter.
- **Party** is a column of large portraits, room for six. It is where the hero's stats are, so it
  has a use before there are followers.

## Not tabs

- **Talents** need the whole screen, their trees being one composed image ([virtues.md](virtues.md),
  Layout). A button in Skills opens them over the menu, as the reader opens over it (D177).
- **The map** is a screen of its own, on M (PAN165).
- **Crafting** opens at a workstation, as a chest opens its screen.
- **A journal** is the Quests tab, and biographies are in Party. Books and notes are items.

## Layout

The tabs run across the top, each an icon, its name and its key. German fits: at 24 px in Corath,
its longest likely names take 926 of the frame's 960 px, with room left in the gaps. The frame is
about 960 by 600 on every tab. Under the tabs, each lays out the space its own way (D218): Items,
Party and Quests in two panes, the left two fifths of the width, whose contents look little alike,
and Skills in three. The [wireframes](https://claude.ai/artifact/7kVhZEQKoyrCtcZtkWd2u8) show each,
the bottom row being the ones chosen, with Quests from the row marked Uniform. What the tabs have in
common is how they behave:

- **A click or focus selects;** hovering only highlights. Were hovering to select, crossing other
  rows on the way to a button would change the detail.
- **Buttons are in the detail,** not on the rows. Enter or a double-click on a row performs the
  first.
- **On a gamepad,** LB and RB step through the tabs.

## Look

Each tab has a color and a plant of its own, in the art nouveau of the portraits: the background
takes the color, and the plant grows in the corners. The rest is drawn once and shared: the
parchment panel, the selected row's plate, the button and the tab's cartouche. The detail's picture
is the item's or skill's own icon on a disc, not an illustration of each. No painted figures: they
would take about a quarter of the width. The frame's outline need not be a rectangle: like the
system menu's, its art may stand out past the panes, which keep their size.
