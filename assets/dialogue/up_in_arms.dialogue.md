# Sergeant Stone's errand {#SgtStoneArmory}

## @intro

```
when: quests.up_in_arms.unstarted
```

Hey, looking for work?

## @intro

```
when: quests.up_in_arms.active
next: armory
```

Did you get a chance to check out the armory?

## @start

> [!ask] What kind of work?

```
when: quests.up_in_arms.unstarted
next: armory
order: 0
```

I need someone to go check out the old Heron Creek Armory.

It's supposed to be abandoned, but I've been hearing rumors of some unusual activity coming from
there.

## armory

> [!ask] Tell me more about the armory.

The Heron Creek armory was originally built as a defense from Tekmelite incursions, about 150 years
ago.

However, there's been little threat of invasion in the last few decades, most of the violence has
been small-scale bandit raids and tribal uprisings.

Because of this, the armory was stripped and mothballed about ten years ago, and the money spent on
improving our patrols.

> [!ask] What do you suspect is happening at the armory?

```
next: watch
```

I'm worried that the Crimson Watch may be gathering there for some unknown purpose.

> [!ask] Where can I find the armory?

It's a short ways north-west from here.

> [!ask] Why can't you check it out yourself?

In a word, politics.

Things are a bit tense right now, with the rivalry between the Marheim Royal Guard and the Crimson
Watch.

I have standing orders not to inflame the situation any further.

Unfortunately, my face is well known, and I can't be caught snooping around outside of my remit.

> All right, I'll check out the armory.

```
when: quests.up_in_arms.unstarted
effect: quests.up_in_arms.accept()
next: @end
```

Outstanding! I'll be waiting for you here when you're finished.

> Sorry, I don't have the time.

```
id: @exit
when: quests.up_in_arms.unstarted
next: @end
```

All right, then, good day to you.

## watch

> [!ask] Who are the Crimson Watch?

```
next: armory
```

The Crimson Watch is an established militia force, in competition with the Guard, also based in
Marheim.

The situation is a bit...complicated.

It's a long story, perhaps later I can fill you in on the history of the two militias, when we have
more time.

> Let's talk about something else.

```
next: armory
```
