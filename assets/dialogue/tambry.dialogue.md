# Tambry {#IvyFischer}

## @intro

Welcome back, what can I get you?

## @start

<!-- Rise and shine, sleepyhead. You drank a lot and passed out last night. -->

> I'm looking for work.

You might want to check in with Sergeant Stone over there.

```
when: quests.up_in_arms.unstarted
next: stone
```

> Goodbye.

```
id: @exit
next: @end
```

## stone

> [!ask] Who is Sergeant Stone?

Matthias Stone is a member of the Marheim Royal Guard, I've known him since I was a girl.

He mostly works in the city, but he comes out here from time to time.

> All right, I'll talk to the sergeant.

```
id: @exit
next: @end
```

# Tambry {#Alcaldesa}

## @intro

<!-- Only the first time -->
Welcome, traveler! I am Phoebe Kallan, the Alcaldesa of our village of Tambry.
What can I do for you today? Do you have any questions I can answer for you?

## @intro

Welcome back! What can I do for you today?

## @start

> [!ask] Tell me more about Tambry.

As you can see, we're not a large village but we are fortunate to be sited along a number of important trade routes.

> [!ask] I heard something about a Festival?

Yes! I'm so glad you asked about that. We've been very busy preparing for the annual Bumbee festival.

Unfortunately, we've had some trouble this year, and there's been some concern that the festival may have to be canceled. This would be tragic for us, as our village economy relies on the visitors coming to the festival.

```
next: festival
```

> Goodbye.

```
id: @exit
next: @end
```

And a good day to you as well. Please don't hesitate to call on me if you have any other questions

## festival

> [!ask] What's a Bumbee?

Why, the bumbee is more than just a melon! It's our heritage, our economy, and the best
dang pie filling this side of Tekmel.

<!-- TODO: come up with a colorful description of bumbees that is different from the guardsman's. -->

> [!ask] Tell me more about the festival.

It's our annual grower's festival, which provides an opportunity for our farmers to show off their unique agricultural creations.

> [!ask] What kind of trouble have you been having?

Really, it's been one thing after another. Each of our top farmers has been beset with problems.

Listen, since you asked - why don't you go talk to the farmers and see what can be done?
I hate to impose on your generosity, but I'm kind of at my wit's end.

```
next: farmers
```

> Let's talk about something else.

```
next: @start
```

## farmers

> [!ask] Who are the farmers having trouble?

(TODO: List names of farmers)

> Sure, I'll go talk to the farmers.

```
id: @exit
next: @end
```

That would be lovely!

> Sorry, I have other tasks that I must do.

Not to worry, dear, I totally understand.

# Tambry {#Poul}

## @intro

Greetings Traveller! Is there anything I can get for you today?

## @intro

Welcome back, what do you need?

## @start

> [!ask] What do you have for sale?

Take a look.

> I'm looking for work.

I'd check at the inn, sometimes there's folks there who need a helping hand.

<!-- TODO: Open shop -->

> Goodbye.

```
id: @exit
next: @end
```

# Guardsman {#Guardsman}

## @intro

Something I can do for you?

## @start

> [!ask] You mentioned a festival?

Indeed! The annual bumbee grower's faire is nearly upon us.

It's the high point of the year around here.

```
next: bumbee
```

> [!ask] Who is the Alcaldesa?

She's the elected leader of our town.

> [!ask] Where can I find the Alcaldesa?

Well, her house is the big one on the left -- you can't miss it.

However, I think right now she might be at Ivy's, organizing the festival.

## bumbee

> [!ask] What's a bumbee?

You've never heard of bumbees? You must really not be from around here.

Anyway, a bumbee is a kind of vegetable that grows around here.

You can do all kinds of things with them. Make bumbee stew, bumbee pie, bumbee wine, even bumbee
candy!

Anyway, you'll find out about it soon enough.

```
next: @start
```

# Tambry {#SgtStone}

## @intro

I don't have anything else for you right now.

## @start

> I didn't catch your name.

```
next: guard
```

Sorry, my name is Matthias Stone. I'm a sergeant in the Marheim Royal Guard.

> Goodbye.

```
id: @exit
next: @end
```

## guard

> [!ask] Who are the Marheim Royal Guard?

```
next: @start
```

The Guard are dedicated to the protection of the city-state of Marheim. That's a large city located
some distance to the southeast from here.

> Let's talk about something else.

```
next: @start
```
