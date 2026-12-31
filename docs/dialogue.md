# Dialogue

A dialogue set's text format and the checks run as it loads, and those of remarks. Which sets an
actor draws on is [Exemplars.md](Exemplars.md)'s (Dialogue and remarks); the controller is
PAN120a's, its screen PAN120a, PAN120d and PAN120e's, remarks PAN120c's, exchanges PAN120i's,
cutscenes PAN199's.

## Model

faery's dialogue is a hub of menus (`dialogueset.schema.json`), and Panoply keeps it:

- **States** each list the player's options, generally six at most: more are grouped into states of
  their own, as submenus.
- **An option** has a caption, a reply of one or more lines shown in turn, its conditions and
  effects, and a `next` state: absent, the conversation stays in the state; `@end`, it ends.
- **Intros** are the options of the reserved state `@intro`, the answers to the unstated question
  that starts a conversation. They have no caption, and the game chooses rather than the player: the
  first whose conditions hold, a later set's before an earlier's, so a quest's greeting comes before
  the actor's own. An intro's `next` defaults to `@start`.

Ink and Yarn write dialogue as text made for prose, and Yarn draws the flow as a graph generated
from the text. That graph is the lesson to take, not the syntax: a Yarn node is a run of lines with
options inside it, which does not fit a hub of menus. faery wrote its sets first as JSON, a large
form of quotes and commas, then in the property editor, which was better but no help in following
transitions.

## Format

A dialogue file is Markdown, in the subset books use (PAN78), as `*.dialogue.md` in
`assets/dialogue/` (D148). As in a book, a heading carrying a label starts an entry, referenced as
`file#Label`; here each entry is a set. It reads as an email reply does: what the player says is
quoted, and the actor answers in plain paragraphs.

- A `##` heading is a state, named by its text. A heading may repeat: sections with the same name
  are one state, in order, as states with the same name pool across sets.
- A blockquote is an option, its text the caption. The option's span runs to the next blockquote or
  heading. A caption may open with its icon, `> [!ask] Who is Sergeant Stone?`, the word after `!`
  being `icon:`'s value, in the form of GitHub's alerts, whose own five kinds previews draw.
- The paragraphs in an option's span are its reply, shown a line at a time, a line to a paragraph. A
  paragraph holding only a code span is a variant's control line (Variants, below), not a line. An
  option with no reply leaves the actor's last line on screen while the options change.
- A fenced code block in an option's span holds its properties, wherever it falls: between caption
  and reply, or after the reply, where `next:` reads in the order of the flow. A property set twice
  is an error.
- In `@intro`, an option has no caption, so each `## @intro` section is one intro: its properties,
  if any, and its greeting.
- A property is a key, a colon and a value, one to a line: `when:` and a formula, `effect:` and an
  effect calling host commands and modules' actions (D162), `next:` and a state, `icon:` (a file's
  name in `assets/dialogue/icons/`, such as `ask`; `say` if none; the engine knows no other),
  `topic:`, `note:` (for the translator), `id:` (Translation, below), `order:` and a whole number
  (options are listed lowest first, 1 if unset, and those with the same number as written, the
  actor's own sets before quests'; an error on an intro), and on an intro `once:` and a topic
  (D196): the intro is taken only while the player does not know the topic, and teaches it, so a
  first greeting is `once: phoebe.met`, which any line can read as `knows("phoebe.met")`. A flag is
  a bare word: `once` on an option, not offered again once chosen, and `repeat`.
- Properties declare facts about their option; they are not steps run in the order written, so where
  one stands in the span changes nothing. The format says when each takes effect: `when:` as the
  menu opens, `effect:` as the option is chosen, before its reply, and `next:` after the reply's
  last line. `next: @end` ends the conversation, an intro's too, the last line first staying for its
  reading time.
- An HTML comment, `<!-- TODO: open the shop -->`, is skipped, whether on lines of its own or within
  a paragraph. Text after a comment that opens a line goes on the next line.
- A name beginning `@` is the engine's: `@intro`, `@start` and `@end`, and `@exit`, an `id:`. Any
  other such name is an error, and every bare name is the author's.
- The way out is the screen's, not the set's: every state lists "Goodbye." last, going to `@end`. An
  option with `id: @exit` takes its place, last in the list, and Escape chooses whichever holds it,
  so a quest's "Actually, before you go…" catches the player leaving (D163).

faery's `Guardsman.Dialogue` (`los-data/meta/regional/village.json`), its greeting varied by the
player's gender, with the lunch quest's greeting before it:

````markdown
# Guardsman {#Guardsman}

## @intro

```
when: quests.free_lunch.seeking
next: lunch
```

Did you find my lunch?

## @intro

`if player().gender == Gender::Male`

Hey, mister, something I can do for you?

`else`

Hey, lady, something I can do for you?

`endif`

## @start

> What do you mean by "expeditioners"?

```
icon: ask
when: knows(Topic::Expeditioners)
next: expeditioners
```

No better than grave robbers, that's what!

Always pokin' around in old tombs, takin' stuff what don't belong to them, never think that they
might unleash some plague of undead horrors on us poor townsfolk!

I'd sooner deal with drunks and vagrants.

## expeditioners

> Do you have a lot of problems with expeditioners?

(TBW)

> Let's talk about something else.

```
repeat
next: @start
```
````

The way out is the screen's, not the set's, so neither state lists a "Goodbye.". "Let's talk about
something else" has no reply: the guardsman's last line stays while `@start`'s options replace the
others.

## Conditions

A condition holds an on-demand formula (D116), and it does one of two things:

- **Whether an option is offered.** An option's `when:` is checked as the menu opens; an option
  whose formula is false is not shown. It is an interaction's `when` (PAN21), the option being an
  interaction offered in a menu. In `@intro`, the same `when` decides whether the game may take that
  intro.
- **Which phrasing is spoken.** An `if` picks among a reply's variants, below.

A set moves a quest on through the quest's own facts and actions ([saga.md](saga.md), Quests), so an
offer is `when: quests.free_lunch.unstarted` and `effect: quests.free_lunch.accept()`. The action
takes effect as the option is chosen, so the options listed next already see it.

## Variants

Part of a reply whose wording depends on the game is written as variants. Each branch is opened by a
control line, a paragraph holding only a code span: `if` and a formula, any number of `else if` and
a formula, and an optional `else`; `endif` closes the group. The first branch whose formula holds is
spoken, evaluated as it is reached, and a branch holds one line or several. Control lines are
paragraphs of their own, so rewrapping never joins them to a line.

````markdown
`if knows(Topic::Undead)`

And you know what they dig up.

`endif`
````

- A group with no `else` is optional, skipped when no formula holds: a remark only a player who
  knows a topic hears.
- Each variant is a whole line, with its own key, so each can be voiced and translated as written
  (X77). Inline alternation (`Hey, {mister|lady}`) is ruled out: it is a variable in all but name,
  and a voice actor cannot record it.
- The player's gender is a `Gender` aspect (`actor::Gender`, Exemplars.md's planned aspects) on
  `Proto.HumanMale` and `Proto.HumanFemale`, read as `player().gender`. The four protagonists are
  two of each, so for the player one `if` and an `else` cover it.
- The same form works for anything else a line varies by: a quest's stage, a reputation, the time of
  day.

## Translation

A language may need a gender split that English does not, on the speaker, the listener or the
subject. Most are fixed when the line is written, but the translator does not know them:

- **The speaker's gender** is the set's actor's, which the extractor attaches (X77).
- **The subject's** is often known only to the author, who writes it in the option's `note:`
  property (`note: "her" is the guardsman's wife`).
- **The player's** is not fixed: the player speaks a caption and hears a reply. A translation splits
  on it where the language needs to, as X77's translator variants.

Each caption and line has a key, which names it in X77's catalogs (Appendix: a translator's view),
in a save, and as a voice file's name. Replies are short, so keys come from place, and the extractor
recovers what a shifted place loses by matching text, as gettext's `msgmerge` does:

- **An option** is keyed by its set, state and caption
  (`village.dialogue#Guardsman/@start/What do you mean by "expeditioners"?`), as faery keyed chosen
  options by set and caption. A reworded caption is a new key: its translation carries over as
  fuzzy, and in a save the option shows as not yet chosen.
- **An intro** is keyed by its ordinal among the `@intro` sections (`…/@intro/2`), having no
  caption.
- **A line** is keyed by its option's or intro's key and its ordinal in the reply, counting every
  spoken paragraph in order, branches included (`…/2`). When a line is inserted or the lines
  reordered, the extractor matches entries by their English within the option and keys them again,
  renaming voice files with them.
- **`id:`** pins an option's or intro's key where the derived one is not stable enough. A `once`
  intro is remembered by its topic, not its key, so a shifted ordinal does not play it again.

## Screen

The screen is faery's ([faery.md](faery.md), Dialogue screen): the actor's line and the player's
options, each with its icon, dimmed once chosen. The portraits are targeting's, the speaker being
the target ([portraits.md](portraits.md)). A reply's lines are shown one at a time, the options only
a moment after the last has faded in. The card and the options are aligned at their bottoms, each
growing upward, so neither moves with the other's height.

- **Advancing.** A line stays for a reading time, `max(2, characters / 20)` seconds as in faery,
  scaled by a reading speed setting (`dialogue.reading_speed`, a divisor); a line with a voice file
  stays for the file's length instead. The time runs from when the line is given, the old line's
  fade, a short pause and the new one's fade included. Space or a click on the line skips it.
- **Choosing.** Enter or a click on an option chooses it; Esc, or a click beside the screen, chooses
  the last, the way out, as faery's Esc did. Space, the skip key, never chooses. The options take no
  input until their fade-in ends, and a key already down then is ignored, so a player skipping lines
  quickly cannot choose an option by accident. Before then Esc does not leave: while a line has
  another, or the conversation's end, after it, it is a guess at the skip key (below).
- **Waiting.** With the options shown, the screen waits for the player: faery's 60-second timeout is
  dropped. Anything that interrupts the actor ends the conversation, through its scoped goal.
- **Teaching the keys** without a line of prompts. Nothing on screen names the skip key until the
  player presses a key they might take for it (Enter, Esc, or E, which opened the conversation)
  while a line has another, or the end, after it: then the prompt line, below the card, shows
  "[Space] Continue" for 4 s, or until the options are due. The guess does nothing else. The
  options' focus highlight likewise appears at the first navigation key (D170). Skipping and
  choosing are actions of PAN33's mapper, so the prompt follows the player's binding, and the
  controls settings list them all.

## Remarks

A remark is lines an actor says unasked, shown on the remark line at the foot of the view, with no
screen and no options. Which remark, and when, is a voice tree's ([behavior.md](behavior.md),
Trees), each line of it a `Speak` naming one remark; the lines live here, for translation (X77).

````markdown
# Guardsman's remarks {#GuardsmanRemarks}

```
remarks
```

## festival

```
topic: tambry.festival
```

Have you come for the festival?
````

- **Format.** An entry whose fenced block, before its first section, holds the flag `remarks` is an
  entry of remarks, not of states. Each `##` heading is a remark, its text the remark's id; its
  paragraphs are its lines, shown in turn, each for its reading time (Screen, Advancing). Its
  properties are `topic:`, what the player learns of by hearing it, and `note:`.
- **Keys.** A remark is keyed by its entry and id (`playground.dialogue#GuardsmanRemarks/festival`),
  a line by the remark's key and its ordinal, as a reply's are. A `Speak` names a remark by its
  entry's asset path and its id: `dialogue/playground.dialogue.md#GuardsmanRemarks/festival`.
- **Checks.** Errors: two remarks with one id, a remark with no line, an option, a property other
  than `topic:` and `note:`, and an id beginning `@`. Variants wait for PAN120h.

## Exchanges

An exchange is talk among actors that the player overhears: two guards at a gate trading gossip, two
followers needling each other on the road. It is a remark spread across a cast, shown on the remark
line, with no screen and no options. A cutscene is an exchange with staging (Cutscenes, below).

````markdown
# Gate gossip {#GateGossip}

```
cast: Guardsman, Sentry
when: is_night()
```

Guardsman: Quiet tonight.

Sentry: Too quiet. The Kallan boy went up the barrow road at dusk.

Guardsman: Then he's a fool, and someone else will fetch him back.
````

- **Format.** An entry with a `cast:` property holds an exchange, not states. Each paragraph is a
  line, opened by a role from the cast and a colon, as in a screenplay; the remark line shows the
  speaker's display name, not the role. Variants work as in a reply, a control line naming no role.
  The other properties are `when:`, `effect:` (run after the last line), `note:`, and the flags
  `once` and `prompt` (Followers, below).
- **Cast.** Roles are bound as the exchange starts: by an `Exchange { with, lines }` goal, the first
  to the actor running it and the second to `with`; by the party, each to the follower of that name.
  A role named for an exemplar gives the extractor its speaker and the speaker's gender (X77); a
  line is keyed by the entry and its ordinal (`tambry.dialogue#GateGossip/2`), as a reply's lines
  are.
- **Running.** An exchange holds the speech floor for its cast, so only they speak, and anyone
  else's remark waits or drops, as the speech floor has it ([behavior.md](behavior.md), Trees). It
  takes each cast member's Voice lane and leaves the bodies alone: the cook keeps stirring as she
  gossips, a follower keeps following. Each speaker looks at the one they answer (PAN178's
  `ActorGaze`, set without a goal). Lines are paced as remarks are. It starts only with the player
  in earshot, and then runs to its last line.
- **Ending early.** A cast member's voice pre-empted (the player's Talk, combat) or a cast member
  leaving play ends it. It does not resume, and a `once` exchange cut off is not counted as played:
  it may come again, from its first line.

### Followers

The followers' chemistry is told in exchanges, pair by pair, as Dragon Age: Inquisition and Mass
Effect: Andromeda tell their parties': several dozen for each pair, most of them `once`, some keyed
to a situation and the rest drawn at random.

- The party starts them, not a follower's goal: one scheduler over the followers present, reading
  every pair's exchanges.
- An exchange flagged `prompt` starts as soon as its `when:` holds and the floor is free: a place, a
  quest's stage. The rest are drawn by a seeded roll among those whose `when:` holds, after a
  cooldown since the last exchange. `played(file#Label)` in a `when:` orders an arc.
- None starts in combat, and combat's start ends one.
- A save keeps the `once` exchanges played, by key.

## Cutscenes

A cutscene is an exchange with stage directions, written as a play's script is: lines and directions
in the order they happen, in one entry. It takes the player's control and its cast's bodies as well
as their voices, and runs to its end.

````markdown
# Waking {#Waking}

```
cast: Ivy = tambry.ivy
scene
```

`player: Pose { clip: "Sleep" }`

`camera(angle: 2.8)`

`Ivy: Travel { to: Actor(player), distance: 1.0 }`

---

Ivy: Up you get. The sun's been up an hour.

---

`talk(Ivy)`
````

- **Format.** An exchange's entry flagged `scene`. Its `cast:` binds each role to an actor by label
  (R72); `player` is always cast. A paragraph holding only a code span is a direction: opened by a
  role and a colon, a goal for that role's body, a SAGA goal literal as a package's trees write it
  ([behavior.md](behavior.md), Format); with no role, a host command, as `effect:` calls (D162).
  Control lines (Variants) begin `if`, `else` and `endif`, so they never read as directions.
- **Passages.** A thematic break (`---`) ends a passage. Within one, each role's lines and
  directions run in order, and the roles run at once; the passage ends when every role's last is
  done: a line after its reading time, a goal when satisfied, `Wait { delay }` when the time is up.
  Passage ends are the only points at which the cast waits for each other.
- **Running.** The cast's body and voice lanes are taken for the scene, and other actors' goals
  pause (R54). Lines show on the remark line, with portraits hidden (X199). A host command ending
  the last passage, as `talk(Ivy)`, hands the player to a conversation. A scene starts from a host
  command, `play_scene("file#Label")`, in an effect.
- **What it leaves.** Nothing is put back when a scene ends: the player stays where it moved them,
  the camera keeps its angle, and whatever its host commands changed stays changed. So a scene,
  however brief, is also a way to change the world in response to a trigger, and every new game
  opens with one (X46). An NPC stays where it was left only until its goals move it, or its precinct
  loads again (D80), so a lasting move is a change of state that its goals or presence read. The
  exception is the hour a flashback is lit for (PAN121), which ends with the scene, skipped or not.
- **Why in a dialogue file.** Its lines are the dialogue format's, keyed and extracted for
  translation like any other, and a script reads in order only if its directions stand between its
  lines. A direction instantiates a goal SAGA defines, as `when:` and `effect:` already hold SAGA
  inside the file, so the scene needs no second asset. A SAGA construct was ruled out for dialogue
  (Alternatives, D148), and a scene is mostly lines.
- **Skipping a line.** A click ends a line's reading time, as in a conversation. The passage still
  waits for its other roles, so nothing settles.
- **Skipping the scene.** Escape skips the rest of the scene, settling each passage left in order,
  since each starts where the last left the cast. The passage is the unit settled, though the player
  has no control to skip one alone.
- **Settling.** A passage settles at once rather than played fast, which would still show, and which
  physics and navigation do not survive. Each goal type a scene may use says what done is and
  applies it: `Travel` places the actor at its route's end, within its `distance`; `Pose` sets its
  clip's last frame, or its hold; `LookAt` sets the facing; `Wait` does nothing. Host commands run,
  camera and fade to their end state. Lines are not shown, but what they teach (`topic:`) is
  learned. Within a passage, a goal's target settles before the goal chasing it, so
  `Travel { to: Actor(player) }` routes to where the player was placed.
- **Who is present (X210).** A scene changes for its cast in two ways. A role marked optional,
  `cast: Ivy? = tambry.ivy`, binds to no one when its actor is absent, and its lines and directions
  drop. Variants work as in an exchange, but a group opens and closes within one passage, so passage
  ends stay the only points the cast waits at; a longer variant is several passages, each with its
  own group. A group's condition is evaluated once, as its passage starts, and settling takes the
  branch chosen. Ambient lines only one follower has are exchanges (Followers, above), and a scene
  only one has is its own entry, by its `when:`.
- **Checks.** Errors: two roles speaking in one passage, since one speaks at a time; an empty
  passage; a direction's role not in the cast; a goal literal or host command that fails to compile;
  a goal of a type that cannot settle; states or options in a scene.

### Open

- **Across a passage end.** An action that spans passages, as Ivy crossing the room over two lines,
  splits now, or the second line waits. A mark carrying it across waits for a scene that needs one.

## Checks

Mistakes in the state machine are caught as the set loads, not by reading a diagram. A set with an
error is not loaded, and the file's other sets are. States reach across a file's sets, not across
files, so a set adding options to a state only another file reaches is reported unreachable.

- Errors:
  - a state other than `@intro` and `@start` that no option reaches
  - a name beginning `@` that the engine does not define
  - a `next:` that names no state
  - an intro's greeting or a reply that could speak no line: every line is in a group without
    `else`, or in an empty branch. One line outside a group, or one group whose every branch, `else`
    among them, holds a line, is enough. A reply with no lines at all is not this; it keeps the last
    line on screen.
  - a group left open, or an `else`, `else if` or `endif` outside one
  - a bare `once` on an intro, which names a topic instead
  - in an exchange, a line not opened by one of its cast's roles, or states beside its lines
  - two options in one state with the same key
  - an icon that names no file, or one given both in the caption and as `icon:`
  - a formula or effect that fails to compile, reported at its line and column in the file
  - a property set twice, an unknown property or flag, a line outside an option, and Markdown the
    format has no place for, such as a list or HTML other than a comment
  - a comment never closed, or text on the line that closes a comment's block
- Warning: an intro after one with no `when:`, which is always taken first.

States from which no option reaches `@end` are not reported: with the screen's way out in every
state, a set needs no `@end` of its own, and most have none.

The checks also run as a file is edited, in VS Code (PAN228). The graph comes after, read-only
(X166).

## Alternatives

Ruled out (D148):

- **A SAGA construct,** as a quest is in [saga.md](saga.md) (Sketch: a quest as a module): harder to
  type, with prose in quotes; harder to teach the language models that will write some of the
  dialogue; and it widens SAGA.
- **Properties as code spans in the caption's blockquote, variants as lists:** the markers crowd the
  caption, and a list item holds a branch of only one line.
- **Properties before the caption,** in fences or `{{…}}`: the block then opens the option, so one
  placed after a reply opens the next option instead, and it reads as the previous option's.
- **`{{…}}` delimiters:** plain text to CommonMark, lexed by hand, and shown raw in a preview.
- **Indented code blocks** for properties: the 4-space rule shifts inside lists, and a stray indent
  turns prose into properties.
- **A prose-first language,** as Ink and Yarn are: a second language, with its own parser and
  highlighter, to build and keep.
- **Structured data,** as KDL or YAML: formulas become strings within strings, losing SAGA's typing.

## Open

- **A translator's own variants.** X77 lets a translation split a line on the player's gender by an
  entry with a suffixed key, but Poedit and Weblate edit only the entries a catalog already holds.
  Either the translator adds such entries in a text editor, or the extractor writes a suffixed
  entry, empty, for keys a language lists as needing one.
- **A moment as a situation.** `when:` reads state, so a follower exchange keyed to a moment (just
  entering a ruin, just winning a fight) needs a memo that expires, or a trigger property of its
  own.
- **An exchange's pace.** Whether two voices need a slower reading time than a remark's.

## Appendix: a translator's view

Part of the French catalog, `fr.po`, as the extractor would write it from the worked example in
`assets/dialogue/village.dialogue.md`, with one line from the lunch quest's set. Each entry's
`msgctxt` is its key without the caption, which is its `msgid`; `#.` lines are what the extractor
knows (X77) and the author's `note:`; `#:` is where the English lives.

```po
msgid ""
msgstr ""
"Language: fr\n"
"Content-Type: text/plain; charset=UTF-8\n"

#. Guardsman (male) to the player.
#: assets/dialogue/village.dialogue.md:10
msgctxt "village.dialogue#Guardsman/@intro/1/1"
msgid "Did you find my lunch?"
msgstr "Vous avez trouvé mon déjeuner ?"

#. Guardsman (male) to the player.
#. Variant: if player().gender == Gender::Male
#: assets/dialogue/village.dialogue.md:16
msgctxt "village.dialogue#Guardsman/@intro/2/1"
msgid "Hey, mister, something I can do for you?"
msgstr "Hé, monsieur, je peux faire quelque chose pour vous ?"

#. Guardsman (male) to the player.
#. Variant: else
#: assets/dialogue/village.dialogue.md:20
msgctxt "village.dialogue#Guardsman/@intro/2/2"
msgid "Hey, lady, something I can do for you?"
msgstr "Hé, madame, je peux faire quelque chose pour vous ?"

#. The player to Guardsman (male): a caption.
#: assets/dialogue/village.dialogue.md:26
msgctxt "village.dialogue#Guardsman/@start"
msgid "What do you mean by \"expeditioners\"?"
msgstr "Qu'entendez-vous par « expéditionnaires » ?"

#. Guardsman (male) to the player.
#: assets/dialogue/village.dialogue.md:34
msgctxt "village.dialogue#Guardsman/@start/What do you mean by \"expeditioners\"?/1"
msgid "No better than grave robbers, that's what!"
msgstr "Pas mieux que des pilleurs de tombes, voilà ce que c'est !"

#. Guardsman (male) to the player.
#: assets/dialogue/village.dialogue.md:39
#, fuzzy
#| msgid "I'd rather deal with drunks."
msgctxt "village.dialogue#Guardsman/@start/What do you mean by \"expeditioners\"?/3"
msgid "I'd sooner deal with drunks and vagrants."
msgstr "Je préfère avoir affaire aux ivrognes."

#. The player to Guardsman (male): a caption.
#: assets/dialogue/tambry.dialogue.md:31
msgctxt "tambry.dialogue#GuardsmanLunch/lunch2"
msgid "Sorry, I don't have the time."
msgstr "Désolé, je n'ai pas le temps."

#  Added by the translator: the player's gender shows in French.
msgctxt "tambry.dialogue#GuardsmanLunch/lunch2|player=female"
msgid "Sorry, I don't have the time."
msgstr "Désolée, je n'ai pas le temps."
```

- The gender variants of the greeting are two entries, each a whole line with its own key, voiced
  apart.
- The fuzzy entry is a line reworded since it was translated: `#|` shows the English the translation
  was made from. As gettext does, the game skips a fuzzy entry and shows the English until the
  translator clears the mark.
- The last entry is X77's translator variant, which the English does not have (Open, A translator's
  own variants).
