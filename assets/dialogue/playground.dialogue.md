# Guardsman {#Guardsman}

## @intro

Something I can do for you?

## @start

> You mentioned a festival?

```
icon: ask
next: bumbee
```

Indeed! The annual bumbee grower's faire is nearly upon us.

It's the high point of the year around here.

> Who is the Alcaldesa?

```
icon: ask
```

She's the elected leader of our town.

> Where can I find the Alcaldesa?

```
icon: ask
```

Well, her house is the big one on the left -- you can't miss it.

However, I think right now she might be at Ivy's, organizing the festival.

## bumbee

> What's a bumbee?

```
icon: ask
next: @start
```

You've never heard of bumbees? You must really not be from around here.

Anyway, a bumbee is a kind of vegetable that grows around here.

You can do all kinds of things with them. Make bumbee stew, bumbee pie, bumbee wine, even bumbee
candy!

Anyway, you'll find out about it soon enough.

# Guardsman's remarks {#GuardsmanRemarks}

```
remarks
```

## peaceful

This is a peaceful town with nice, pleasant folks. I'd like to keep it that way.

## ivy

Talk to Ivy if you need a place to sleep.

## festival

```
topic: tambry.festival
```

Have you come for the festival?

## alcaldesa

```
topic: tambry.alcaldesa
```

New in town? You should probably talk to the Alcaldesa.

# Guardsman's gripes {#GuardsmanGripes}

```
remarks
```

## expeditioners

```
topic: tambry.expeditioners
note: a placeholder, for the author to rewrite
```

More expeditioners on the road this morning. Grave robbers, the lot of them.

They go poking in the old tombs, and it's us who'll pay for what they let out.

# Master of Ceremonies {#ArenaMaster}

## @intro

```
when: in_trial()
next: @end
note: a placeholder, for the author to rewrite
```

Your opponents are waiting. The ring is behind me.

## @intro

```
note: a placeholder, for the author to rewrite
```

Welcome to the arena! Whom will you face?

## @start

> One henchman.

```
effect: begin_trial(self, 1); spawn_foe(self, "exemplars/characters.exem.json#Henchman", 2.0, 7.0)
next: @end
note: a placeholder, for the author to rewrite
```

One henchman it is. Step into the ring when you're ready.

> A pair of henchmen.

```
effect: begin_trial(self, 2); spawn_foe(self, "exemplars/characters.exem.json#Henchman", 0.5, 7.0); spawn_foe(self, "exemplars/characters.exem.json#Henchman", 3.5, 7.0)
next: @end
note: a placeholder, for the author to rewrite
```

A pair of them! Step into the ring when you're ready.
