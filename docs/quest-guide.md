# Quest author's guide

How to turn a story into steps the engine can run. For the storytelling itself, see [Storytelling in
Open World Games][essay]; for syntax, [saga.md](saga.md) (Quests) and [dialogue.md](dialogue.md).

[essay]: https://dreamertalin.medium.com/storytelling-in-open-world-games-e73b0bc1b1b

## Two ways to start

- **From the story.** Write what happens, then find the player actions that move it along. This
  tends to make the better drama. The risk is a story that needs something the engine lacks, and now
  and then something it will never have.
- **From the building blocks.** Pick a few steps from the tables below and look for the story that
  connects them. This suits puzzles. The risk is a chain of errands with nobody at its heart.

Either way, the quest ends up as a series of steps, each something the player does.

## Steps

What the player can do, and how the quest finds out. An id in the last column is the work a step
still waits for.

| The player           | How it is built                                                  | Waits for |
| -------------------- | ---------------------------------------------------------------- | --------- |
| Talks to someone     | A dialogue option whose `effect:` calls the quest's action       |           |
| Makes a choice       | Several options, each calling a different action                 |           |
| Is given something   | `give_item` in an option's effect                                |           |
| Hands something over | An option offered `when:` they have the item; `take_item`        |           |
| Finds something      | An item in a container; the stage's `next` watches `has_item`    |           |
| Uses something       | An object with an interaction of its own, which gives an item    |           |
| Defeats someone      | A named foe, killed or made to yield, at any time                | X279      |
| Defeats a few        | Foes of one kind, with a stage for each defeat                   | X279      |
| Loots a body         | An item the foe carries, watched by `has_item`                   | PAN198    |
| Reaches a place      | A stage that advances as the player comes near                   | PAN120q   |
| Waits in a place     | A stage that advances when the player is there at a given hour   | PAN120q, PAN121 |
| Escorts someone      | A character who follows until a stage releases them   | X131, X123 |
| Solves a mechanism   | Switches and plates wired to doors and traps                     | PAN79     |

Waiting is dull unless something comes of it, so give the player a reason to be there and something
to see when the hour arrives.

If you need a large number of defeats, look for the story again. Why these foes, and who is waiting
to hear that they are gone?

Two things the player does that a quest cannot notice yet:

- **Hearing a remark.** Characters speak up as the player passes, but nothing records that the
  player heard (PAN120j).
- **Reading.** Signs and books can be read, and reading never moves a quest. Taking the document
  can.

What the quest can change in return:

| The quest                                | How it is built                        | Waits for      |
| ---------------------------------------- | -------------------------------------- | -------------- |
| Gives a character new things to say      | A role's `lines`                       |                |
| Tells the player what to do next         | A stage's `hint`                       |                |
| Points to a place on the map             | A stage's `marker`                     | PAN120r        |
| Makes a character appear or leave        | A role's presence                      | PAN125b, X123  |
| Changes what a character does            | A role's goals                         | X123           |
| Makes scenery appear or go               | A layer with a condition               | X109           |
| Plays a scene                            | A cutscene, as one of dialogue's forms | PAN199         |
| Changes the ground, as a road or furrow  | Not possible: the ground is fixed      |                |

## A new coat of paint

Before deciding that the engine cannot do something, ask what the player would see and press. A step
is a mechanism plus its paint, and the paint is yours: the object, the caption, the icon, the pose
and the words.

There is no "pray" command. But a shrine is a button in other clothes:

```rust
aspect Shrine for Fixture {
    state prayed: bool = false,

    interaction pray {
        caption: "Pray",
        when: !prayed,
        perform: {
            prayed = true;
            give_item(player, "exemplars/quest-items.exem.json#Blessing", 1)
        },
    }
}
```

The quest sees the blessing arrive as it would a lunch taken from a chest.

| The story says           | The mechanism                                                      |
| ------------------------ | ------------------------------------------------------------------ |
| Pray, dig, ring the bell | An object with an interaction                                      |
| Search the desk          | A container                                                        |
| Bow, bribe, stay silent  | A dialogue option: a caption can be an act as well as a line       |
| Persuade the magistrate  | An option offered only to someone carrying the right evidence      |
| Learn a secret           | An item that holds it: a letter, a torn sleeve                     |
| Recognize a stolen ring  | An option offered while the player carries it                      |

Paint has a limit: the player must be able to tell what will happen. A shrine that offers "Pray" is
clear. A shrine that must be opened like a chest is a chest that looks wrong.

If no paint will do, the story needs something new. Prefer a new object or interaction, which is
content, to a new kind of step, which is engine work. A new kind of step is worth building when more
than one quest will use it.

## Scenes

A cutscene (PAN199) can show what play cannot. Its characters walk, pose, look at one another and
speak on cue, which is enough for a quarrel, a ritual, a coronation or a royal ball.

- **Show it through people.** The models cannot show a wound, but a friend can ask about it, and the
  answer can be a lie. How people react often says more than the thing itself.
- **Suggest the crowd.** Expect about a dozen characters on screen. A ball is two couples dancing, a
  few guests watching, and music from the next room.
- **Show what the player caused.** A scene is the place for the result of a choice or a victory, not
  for making the choice or winning the fight.
- **Use few, and keep them short.** The player can only watch, and may skip the scene, so the hint
  or the dialogue afterward should make sense without it.

## Quests that do not break

The world is open, so players arrive early, late and from the wrong side.

- **Track what is true, not what was done.** "The player has the lunch" survives any order of
  events. "The player was told about the lunch, then searched the room" does not.
- **Let the player start in the middle.** Someone who finds the lost thing before meeting its owner
  should be able to say so. An action can move an unstarted quest straight to a later stage.
- **Make clues helpful, not required.** A clue points to the next place. If the player goes there
  without it, the quest should carry on.
- **Expect the thing to be there already.** Whatever cannot appear on cue is in the world from the
  start of the game, so decide what a player makes of it before the quest.
- **Keep clues solid.** An object the character carries is something the quest can check, and the
  player never knows more than the character does.

## Example: "A Free Lunch"

| Step                             | Built from                                                           |
| -------------------------------- | -------------------------------------------------------------------- |
| The guardsman asks a favor       | An option in place of "Goodbye.", whose replies lead to `accept()`   |
| Find his lunch                   | An item in a sarcophagus; `Found` when the player has it             |
| Bring it back                    | An option offered at `Found`; `deliver()` takes the lunch            |

The files are `assets/quests/free_lunch.saga` and `assets/dialogue/free_lunch.dialogue.md`. A new
quest also needs a line in `assets/quests/index.quests.json`.
