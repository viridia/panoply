# Shekku {#Shekku}

<!-- Draft lines, from the author's notes. He calls himself "Shekku", never "I", "me" or "my", uses no
passive voice, and tells the past in the present tense. -->

<!-- States pool with those of the quest's set, which has one named "tools". -->

## @intro

Shekku stands on his own feet. Shekku recommends it.

## @start

> Where are you from?

```
when: quests.howling_in_the_hills.completed
icon: ask
```

Zurtheim. A far land, far across the sea.

Many of Shekku's people live there. Long ago they have farms, and cities. Then the God-Kings hunt
them, so they leave it all, and they run. Nobody finds a people who do not stay.

The God-Kings go. And still Shekku's people run! A thousand years, two thousand. It is what they
know.

Now they build again. Farms. Cities. Grandmothers complain. But a roof is a nice thing, when it
rains.

> So who were those creatures that captured you?

```
when: quests.howling_in_the_hills.completed
icon: ask
next: twrg
```

Reshari, same as Shekku. You look, and you see one kind. There are two.

Shekku runs with the Twyrrr. In Shekku's tongue this says "run free". One runs, or all run: same
word.

The others, Twyrrr call Twrg. Walk through deep mud, and listen to your feet. Twrg. Twrg. Twrg.

They do not like this name. They call themselves the Tools. And their leader? The Very Good Tool.

> Tell me about your people.

```
when: quests.howling_in_the_hills.completed
icon: ask
next: people
```

Before the God-Kings come, Reshari are already here.

Twyrrr fight strong, and fight crafty. Twyrrr know the ways of the spirits. And Twyrrr appetites are
not as delicate as yours.

> What brings you to this part of the world?

```
when: quests.howling_in_the_hills.completed
icon: ask
next: ruins
```

Old ruins! In Zurtheim, Twyrrr dig, and they find a city. Great halls. Fine stones. Older than the
God-Kings! And Reshari build it.

So maybe Reshari build here too. Shekku comes to look. And Shekku comes to tell the Twyrrr who live
here, because nobody tells them.

## twrg

> Why would anyone want to be called a tool?

```
icon: ask
```

Long ago, the God-Kings catch Reshari, and they change them. They do this with brainscreamer. You say
"magick".

It makes them fierce. And it makes them hwrrgsk. What do you say for this? Com-plian-ant.

> What did they want with you?

```
icon: ask
```

The Tools wait for the God-Kings. One day the God-Kings come back and rule the world, they say, and
the Tools stand ready to serve.

Twyrrr do not serve. So the Tools find another way to serve Twyrrr.

First as an offering. Then as supper.

> Did they have something against you in particular?

```
icon: ask
```

Shekku tells everyone: before the God-Kings, Reshari build cities.

The Tools say no. Before the God-Kings, they say, Reshari are only animals, and animals do not build
cities. So Shekku lies. And who tells this lie is an abomination.

Shekku offers to show them the stones. They do not want to see the stones.

> Let's talk about something else.

```
repeat
next: @start
```

## people

> What do you mean, "not as delicate"?

```
icon: ask
next: carrion
```

You humans find a corpse, one week old, and nobody touches it. Nobody! And it is so tasty.

> Let's talk about something else.

```
repeat
next: @start
```

## carrion

> What, you're carrion-eaters?

```
next: @start
```

There is no carrying on. Just good meat. Waste nothing.

> Let's talk about something else.

```
repeat
next: @start
```

## ruins

> You sure seem to know a lot of history.

Somebody must! People find an old wall, fallen down. They take the stones. They build a new wall,
same place, same way. Then they stand around and wonder why it falls down.

Who forgets the past must do the past again. Every hole Shekku digs says this.

And who remembers the past? Shekku remembers. Shekku gets to watch everyone else do it again.

> Let's talk about something else.

```
repeat
next: @start
```
