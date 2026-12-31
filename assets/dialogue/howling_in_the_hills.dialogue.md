# The prisoner {#Prisoner}

<!-- Draft lines. He calls himself "Shekku", never "I", "me" or "my", and uses no passive voice. -->

## @intro

```
when: quests.howling_in_the_hills.unstarted
```

You find Shekku hanging. This does not happen to Shekku every day.

## @intro

```
when: quests.howling_in_the_hills.active
```

You come back! Shekku stays right here. Shekku has little choice.

## @start

> Was that you howling?

```
when: !quests.howling_in_the_hills.completed
order: 0
```

Shekku was not howling. Shekku was *calling*.

> Who were those guys?

```
when: !quests.howling_in_the_hills.completed
order: 0
next: tools
```

Tools.

> You look like you could use some help.

```
when: quests.howling_in_the_hills.unstarted
next: key
order: 1
```

Shekku digs. Shekku looks down, at old stones. Shekku does not look behind.

So now Shekku hangs. The ones who chain Shekku keep a key, and they keep it close. Shekku hears
them shut a lid on it.

> I found this key in the chest over there.

```
when: quests.howling_in_the_hills.active && has_item(player, "exemplars/quest-items.exem.json#ManacleKey")
next: why
order: 0
```

That key! That key opens these.

But wait. You do not know Shekku. Why do you free Shekku?

> [!ask] Where did you say the key was?

```
when: quests.howling_in_the_hills.active && !has_item(player, "exemplars/quest-items.exem.json#ManacleKey")
```

Close. They chain Shekku, they walk a little, and Shekku hears a lid shut.

## key

> I'll look around for the key.

```
effect: quests.howling_in_the_hills.accept()
next: @end
```

Good. Shekku waits here.

> I found this key in the chest over there.

```
when: has_item(player, "exemplars/quest-items.exem.json#ManacleKey")
effect: quests.howling_in_the_hills.accept()
next: why
```

That key! That key opens these.

But wait. You do not know Shekku. Why do you free Shekku?

## why

> [!just] You don't deserve to be chained up if you haven't done anything wrong.

```
effect: quests.howling_in_the_hills.free()
next: @end
```

Shekku digs, and Shekku asks questions. Where Shekku comes from, neither one is wrong.

You judge well. Shekku thanks you.

> [!merc] I felt bad seeing you all chained up like that.

```
effect: quests.howling_in_the_hills.free()
next: @end
```

You see a stranger hurt, and it hurts you. Shekku remembers this.

Shekku thanks you.

> Someone offers to unchain you and you stop to ask questions?

```
once
```

Shekku cannot help it! Shekku is a scholar. Shekku lives by asking, and what Shekku does not know
itches.

So. Why do you free Shekku?

## tools

> You need me to find your tools?

```
next: @start
```

No no. They call themselves "The Tools". Long story. Shekku tells after.
