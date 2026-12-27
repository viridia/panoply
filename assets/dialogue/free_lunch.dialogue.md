# Guardsman's lunch {#GuardsmanLunch}

## @start

> Here's the lunch you asked for.

```
when: quests.free_lunch.can_deliver
effect: quests.free_lunch.deliver()
next: @end
order: 0
```

Thanks, you're a life-saver!

> Goodbye.

```
id: @exit
when: quests.free_lunch.unstarted
next: lunch
repeat
```

Actually, before you go...

## lunch

> [!ask] What is it?

```
next: lunch2
```

I left my lunch in the other room. I can't leave my post right now, but I sure am hungry. Would you
mind getting it for me and bringing it here?

## lunch2

> All right, I'll fetch the lunch.

```
effect: quests.free_lunch.accept()
next: @end
```

> Sorry, I don't have the time.

```
id: @exit
next: @end
```

All right, then, good day to you.
