//! A conversation on faery's rules ([behavior.md](../../../docs/behavior.md), Behavior packages):
//! the greeting, the options of each state pooled across the speaker's sets, and the screen's way
//! out, which a set may shadow.

use std::collections::HashSet;

use bevy::prelude::*;
use panoply_actors::{PlayerTarget, PlayerThreat, Talk};
use panoply_core::ScreenExempt;
use panoply_goals::GoalClock;
use panoply_saga::HostState;

use crate::{
    format::{Next, DEFAULT_ICON, DEFAULT_ORDER, END, EXIT, START},
    roles::role_sets,
    DialogueOption, DialogueSet, Dialogues, SpeechFloor,
};

/// What the player has chosen and heard, by key: chosen options are dimmed, and a chosen `once`
/// option or a heard `once` intro is not offered again. Not saved until saves land (PAN82).
#[derive(Resource, Debug, Default)]
pub struct DialogueMemory {
    pub chosen: HashSet<String>,
}

/// An option as the screen lists it.
#[derive(Clone)]
pub struct ShownOption {
    pub option: DialogueOption,
    /// Chosen before, and not `repeat`: shown dimmed.
    pub chosen: bool,
}

/// The conversation under way, one at a time.
#[derive(Resource)]
pub struct OpenConversation {
    pub speaker: Entity,
    sets: Vec<Handle<DialogueSet>>,
    /// The state whose options are listed.
    pub state: String,
    /// What the speaker said last, a line to an entry.
    pub lines: Vec<String>,
    /// The line of `lines` being spoken; the options are offered with the last.
    pub line: usize,
    pub options: Vec<ShownOption>,
    /// The reply being spoken is the conversation's last: it ends after the reply's last line,
    /// offering no options.
    pub ending: bool,
}

impl OpenConversation {
    /// The line being spoken, if the speaker has said any.
    pub fn spoken(&self) -> Option<&str> {
        self.lines.get(self.line).map(String::as_str)
    }

    /// Whether the line spoken is the reply's last, or there is none.
    pub fn at_last_line(&self) -> bool {
        self.line + 1 >= self.lines.len()
    }

    /// Whether the conversation goes on by itself once the line spoken has been read, to the next
    /// line or to its end. If not, the options are offered, and it waits for the player.
    pub fn goes_on(&self) -> bool {
        self.ending || !self.at_last_line()
    }
}

/// The conversation has changed: opened, or an option chosen. The screen follows it.
#[derive(Event, Debug, Clone, Copy)]
pub struct ConversationChanged;

/// The conversation with `speaker` has ended.
#[derive(Event, Debug, Clone, Copy)]
pub struct ConversationEnded {
    pub speaker: Entity,
}

/// The screen's way out, offered last in every state unless a set's option takes its `id`.
fn way_out() -> DialogueOption {
    DialogueOption {
        key: EXIT.into(),
        caption: Some("Goodbye.".into()),
        reply: Vec::new(),
        when: None,
        effect: None,
        next: Next::End,
        icon: DEFAULT_ICON.into(),
        topic: None,
        note: None,
        id: Some(EXIT.into()),
        once: false,
        repeat: true,
        order: DEFAULT_ORDER,
    }
}

/// The speaker's sets, as loaded.
fn sets<'a>(world: &'a World, handles: &[Handle<DialogueSet>]) -> Vec<&'a DialogueSet> {
    let Some(assets) = world.get_resource::<Assets<DialogueSet>>() else {
        return Vec::new();
    };
    handles
        .iter()
        .filter_map(|handle| assets.get(handle))
        .collect()
}

/// Opens a conversation with `speaker` on its [`Dialogues`], then the sets that running quests add
/// to it: its greeting, the first intro whose `when` holds that it has not spoken if `once`, a
/// later set's before an earlier's, then the options of the state it goes to. The speaker becomes
/// the player's target. False, with nothing opened, if one is open already or the speaker has no
/// [`Dialogues`].
pub fn open_conversation(world: &mut World, host: &HostState, speaker: Entity) -> bool {
    if world.contains_resource::<OpenConversation>() {
        return false;
    }
    let Some(mut handles) = world.get::<Dialogues>(speaker).map(|d| d.handles.clone()) else {
        warn!("Actor {speaker} has no dialogue to talk with");
        return false;
    };
    handles.extend(role_sets(world, speaker));
    let memory = world
        .get_resource_or_init::<DialogueMemory>()
        .chosen
        .clone();
    let intro = sets(world, &handles)
        .iter()
        .rev()
        .flat_map(|set| &set.intros)
        .find(|intro| {
            !(intro.once && memory.contains(&intro.key)) && intro.enabled(world, host, speaker)
        })
        .cloned();
    let (lines, state, ending) = match intro {
        Some(intro) => {
            world
                .resource_mut::<DialogueMemory>()
                .chosen
                .insert(intro.key.clone());
            let ending = matches!(intro.next, Next::End);
            let state = match intro.next {
                Next::State(name) => name,
                Next::End => END.into(),
                Next::Stay => START.into(),
            };
            (intro.reply, state, ending)
        }
        None => (Vec::new(), START.into(), false),
    };
    let options = match ending {
        true => Vec::new(),
        false => list_options(world, host, speaker, &handles, &state),
    };
    world.insert_resource(OpenConversation {
        speaker,
        sets: handles,
        state,
        lines,
        line: 0,
        options,
        ending,
    });
    world.entity_mut(speaker).insert(ScreenExempt);
    SpeechFloor::take_for_conversation(world, speaker);
    world.get_resource_or_init::<PlayerTarget>().0 = Some(speaker);
    world.trigger(ConversationChanged);
    true
}

/// The options of `state` offered now: pooled across the sets, those whose `when` fails and spent
/// `once` options left out, the first with a given `id` hiding the rest. They are listed by their
/// `order`, those with the same one as pooled, then the way out last, a set's own if one takes its
/// `id`.
fn list_options(
    world: &World,
    host: &HostState,
    speaker: Entity,
    handles: &[Handle<DialogueSet>],
    state: &str,
) -> Vec<ShownOption> {
    let memory = world.get_resource::<DialogueMemory>();
    let chosen = |key: &str| memory.is_some_and(|memory| memory.chosen.contains(key));
    let mut ids = HashSet::new();
    let mut options: Vec<ShownOption> = sets(world, handles)
        .iter()
        .filter_map(|set| set.state(state))
        .flat_map(|state| &state.options)
        .filter(|option| !(option.once && chosen(&option.key)))
        .filter(|option| option.enabled(world, host, speaker))
        .filter(|option| option.id.as_ref().is_none_or(|id| ids.insert(id.clone())))
        .map(|option| ShownOption {
            option: option.clone(),
            chosen: !option.repeat && chosen(&option.key),
        })
        .collect();
    options.sort_by_key(|shown| shown.option.order);
    let exit = match options
        .iter()
        .position(|shown| shown.option.id.as_deref() == Some(EXIT))
    {
        Some(index) => options.remove(index),
        None => ShownOption {
            option: way_out(),
            chosen: false,
        },
    };
    options.push(exit);
    options
}

/// Chooses the option listed at `index`: it is remembered, its effect runs, its reply is shown,
/// keeping the last line if it has none, and the conversation goes where it says. One that ends it
/// does so at once if it has no reply, or after the reply's last line.
pub fn choose(world: &mut World, host: &HostState, index: usize) {
    let Some((speaker, option)) = world
        .get_resource::<OpenConversation>()
        .and_then(|open| Some((open.speaker, open.options.get(index)?.option.clone())))
    else {
        return;
    };
    world
        .get_resource_or_init::<DialogueMemory>()
        .chosen
        .insert(option.key.clone());
    option.perform(world, host, speaker);
    let Some(mut open) = world.get_resource_mut::<OpenConversation>() else {
        return;
    };
    let state = match option.next {
        Next::End if option.reply.is_empty() => {
            end_conversation(world);
            return;
        }
        Next::End => {
            open.lines = option.reply;
            open.line = 0;
            open.state = END.into();
            open.options = Vec::new();
            open.ending = true;
            world.trigger(ConversationChanged);
            return;
        }
        Next::Stay => open.state.clone(),
        Next::State(name) => name,
    };
    let handles = open.sets.clone();
    let options = list_options(world, host, speaker, &handles, &state);
    let mut open = world.resource_mut::<OpenConversation>();
    if !option.reply.is_empty() {
        open.lines = option.reply;
        open.line = 0;
    }
    open.state = state;
    open.options = options;
    world.trigger(ConversationChanged);
}

/// Goes on to the reply's next line, or after the last line of a reply that ends the conversation,
/// ends it. Does nothing while the options are offered.
pub fn next_line(world: &mut World) {
    let Some(mut open) = world.get_resource_mut::<OpenConversation>() else {
        return;
    };
    if open.at_last_line() {
        if open.ending {
            end_conversation(world);
        }
        return;
    }
    open.line += 1;
    world.trigger(ConversationChanged);
}

/// Chooses the way out, or the option of a set that took its place.
pub fn choose_exit(world: &mut World, host: &HostState) {
    let index = world.get_resource::<OpenConversation>().and_then(|open| {
        open.options
            .iter()
            .position(|shown| shown.option.id.as_deref() == Some(EXIT))
    });
    match index {
        Some(index) => choose(world, host, index),
        None => end_conversation(world),
    }
}

/// Ends the conversation under way: the speaker is no longer asked to talk, its goals hold behind a
/// screen again, and it is no longer the player's target, unless what was said turned it on them.
pub fn end_conversation(world: &mut World) {
    let Some(open) = world.remove_resource::<OpenConversation>() else {
        return;
    };
    let speaker = open.speaker;
    if let Ok(mut entity) = world.get_entity_mut(speaker) {
        entity.remove::<ScreenExempt>();
        if let Some(mut talk) = entity.get_mut::<Talk>() {
            talk.asked = false;
        }
    }
    if world.get::<PlayerThreat>(speaker).is_none() {
        if let Some(mut target) = world.get_resource_mut::<PlayerTarget>() {
            if target.0 == Some(speaker) {
                target.0 = None;
            }
        }
    }
    let now = world
        .get_resource::<GoalClock>()
        .map_or(0., |clock| clock.0);
    SpeechFloor::release(world, speaker, now);
    world.trigger(ConversationEnded { speaker });
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use bevy::ecs::system::EntityCommand;
    use futures_lite::future::block_on;
    use panoply_exemplar::{Exemplar, ExemplarData, InstanceKind, UpdateAspects};
    use panoply_items::{add_item_functions, entries_of, item_definition, ItemDefinitions};
    use panoply_saga::{
        ExprType, HostParam, InvocationContext, NoImports, ScriptVm, StackValue, VMError,
    };

    use super::*;
    use crate::read_sets;

    /// What formulas read: `self.alert.on`.
    #[derive(Component, Reflect, Default)]
    struct Alert {
        on: bool,
    }

    /// What `ring(target)` has done.
    #[derive(Component, Default)]
    struct Rung(u32);

    fn ring(ctx: &mut InvocationContext) -> Result<(), VMError> {
        let target: Entity = ctx.arg()?;
        ctx.queue(move |world: &mut World| {
            if let Some(mut rung) = world.get_mut::<Rung>(target) {
                rung.0 += 1;
            }
        })
    }

    pub(crate) fn host() -> HostState {
        let mut host = HostState::new();
        host.add_component::<Alert>("alert");
        host.add_command(
            "ring",
            ring,
            vec![HostParam {
                name: "target".into(),
                ty: ExprType::Entity,
            }],
        );
        host
    }

    /// A speaker whose sets are the files' sets, in order.
    pub(crate) fn speaker(world: &mut World, host: &HostState, files: &[&str]) -> Entity {
        world.init_resource::<Assets<DialogueSet>>();
        let mut handles = Vec::new();
        for (index, text) in files.iter().enumerate() {
            let path = format!("dialogue/t{index}.dialogue.md");
            for (_, set) in block_on(read_sets(&path, text, host, &mut NoImports)) {
                handles.push(world.resource_mut::<Assets<DialogueSet>>().add(set));
            }
        }
        world
            .spawn((
                Dialogues {
                    sets: Vec::new(),
                    handles,
                },
                Talk { asked: true },
                Alert::default(),
                Rung::default(),
            ))
            .id()
    }

    fn captions(world: &World) -> Vec<String> {
        world
            .resource::<OpenConversation>()
            .options
            .iter()
            .map(|shown| {
                let caption = shown.option.caption.clone().unwrap_or_default();
                if shown.chosen {
                    format!("({caption})")
                } else {
                    caption
                }
            })
            .collect()
    }

    fn lines(world: &World) -> Vec<String> {
        world.resource::<OpenConversation>().lines.clone()
    }

    fn spoken(world: &World) -> Option<String> {
        world
            .resource::<OpenConversation>()
            .spoken()
            .map(String::from)
    }

    pub(crate) const BASE: &str = "# Guard {#Guard}

## @intro

Something I can do for you?

## @start

> Who are you?

A guard.

> Ring the bell.

```
effect: ring(self)
next: bell
```

It rings.

> Only when alert.

```
when: self.alert.on
```

## bell

> Again.

```
once
effect: ring(self)
```

> Back.

```
next: @start
```
";

    const QUEST: &str = "# Lunch {#Lunch}

## @intro

```
when: self.alert.on
```

Did you find my lunch?

## @start

> Goodbye.

```
id: @exit
next: lunch
```

Actually, before you go...

## lunch

> What is it?

```
next: @end
```
";

    #[test]
    fn a_conversation_greets_lists_and_chooses() {
        let host = host();
        let mut world = World::new();
        let guard = speaker(&mut world, &host, &[BASE]);
        assert!(open_conversation(&mut world, &host, guard));
        assert!(world.entity(guard).contains::<ScreenExempt>());
        assert_eq!(lines(&world), ["Something I can do for you?"]);
        // The `when` that fails leaves its option out; the way out comes last.
        assert_eq!(
            captions(&world),
            ["Who are you?", "Ring the bell.", "Goodbye."]
        );

        choose(&mut world, &host, 0);
        assert_eq!(lines(&world), ["A guard."]);
        // Staying in the state, the chosen option is dimmed.
        assert_eq!(
            captions(&world),
            ["(Who are you?)", "Ring the bell.", "Goodbye."]
        );

        // The effect runs as it is chosen.
        choose(&mut world, &host, 1);
        assert_eq!(world.get::<Rung>(guard).unwrap().0, 1);
        assert_eq!(lines(&world), ["It rings."]);
        assert_eq!(captions(&world), ["Again.", "Back.", "Goodbye."]);

        // A `once` option goes once chosen, and one with no reply keeps the last line.
        choose(&mut world, &host, 0);
        assert_eq!(world.get::<Rung>(guard).unwrap().0, 2);
        assert_eq!(captions(&world), ["Back.", "Goodbye."]);
        assert_eq!(lines(&world), ["It rings."]);

        choose_exit(&mut world, &host);
        assert!(!world.contains_resource::<OpenConversation>());
        assert!(!world.get::<Talk>(guard).unwrap().asked);
        assert!(!world.entity(guard).contains::<ScreenExempt>());
    }

    #[test]
    fn ending_lets_go_of_the_speaker_unless_it_turned_on_the_player() {
        let host = host();
        let mut world = World::new();
        let guard = speaker(&mut world, &host, &[BASE]);
        let other = world.spawn_empty().id();

        assert!(open_conversation(&mut world, &host, guard));
        end_conversation(&mut world);
        assert_eq!(world.resource::<PlayerTarget>().0, None);

        assert!(open_conversation(&mut world, &host, guard));
        world.resource_mut::<PlayerTarget>().0 = Some(other);
        end_conversation(&mut world);
        assert_eq!(world.resource::<PlayerTarget>().0, Some(other));

        assert!(open_conversation(&mut world, &host, guard));
        world.entity_mut(guard).insert(PlayerThreat);
        end_conversation(&mut world);
        assert_eq!(world.resource::<PlayerTarget>().0, Some(guard));
    }

    #[test]
    fn a_reset_ends_a_conversation_and_forgets_it() {
        let host = host();
        let mut world = World::new();
        let guard = speaker(&mut world, &host, &[BASE]);
        world.insert_resource(GoalClock(100.));
        assert!(open_conversation(&mut world, &host, guard));
        choose(&mut world, &host, 0);
        assert!(!world.resource::<DialogueMemory>().chosen.is_empty());

        // The reset may have despawned the speaker already.
        world.despawn(guard);
        crate::reset_dialogue(&mut world);
        assert!(!world.contains_resource::<OpenConversation>());
        assert!(world.resource::<DialogueMemory>().chosen.is_empty());
        let floor = world.resource::<SpeechFloor>();
        // Not free only from a time the goals' clock, set back too, is long from reaching.
        assert_eq!((floor.holder, floor.free_at), (None, 0.));
    }

    #[test]
    fn a_later_sets_intro_comes_first_and_its_option_shadows_the_way_out() {
        let host = host();
        let mut world = World::new();
        let guard = speaker(&mut world, &host, &[BASE, QUEST]);
        world.get_mut::<Alert>(guard).unwrap().on = true;
        assert!(open_conversation(&mut world, &host, guard));
        assert_eq!(world.resource::<PlayerTarget>().0, Some(guard));
        assert_eq!(lines(&world), ["Did you find my lunch?"]);
        assert_eq!(
            captions(&world),
            [
                "Who are you?",
                "Ring the bell.",
                "Only when alert.",
                "Goodbye."
            ]
        );

        // The way out is the quest's, which goes on to `lunch`.
        choose_exit(&mut world, &host);
        assert!(world.contains_resource::<OpenConversation>());
        assert_eq!(lines(&world), ["Actually, before you go\u{2026}"]);
        assert_eq!(captions(&world), ["What is it?", "Goodbye."]);
        choose(&mut world, &host, 0);
        assert!(!world.contains_resource::<OpenConversation>());
    }

    #[test]
    fn a_reply_is_spoken_a_line_at_a_time() {
        const TALKER: &str = "# Talker {#Talker}

## @intro

Well met.

## @start

> Tell me a story.

Once upon a time.

The end.

> Go on.
";
        let host = host();
        let mut world = World::new();
        let talker = speaker(&mut world, &host, &[TALKER]);
        assert!(open_conversation(&mut world, &host, talker));
        // A single line is the last at once.
        assert!(world.resource::<OpenConversation>().at_last_line());
        next_line(&mut world);
        assert_eq!(spoken(&world).as_deref(), Some("Well met."));

        choose(&mut world, &host, 0);
        assert_eq!(spoken(&world).as_deref(), Some("Once upon a time."));
        assert!(!world.resource::<OpenConversation>().at_last_line());
        next_line(&mut world);
        assert_eq!(spoken(&world).as_deref(), Some("The end."));
        assert!(world.resource::<OpenConversation>().at_last_line());
        next_line(&mut world);
        assert_eq!(spoken(&world).as_deref(), Some("The end."));

        // An option with no reply keeps the last line, still the last.
        choose(&mut world, &host, 1);
        assert_eq!(spoken(&world).as_deref(), Some("The end."));
        assert!(world.resource::<OpenConversation>().at_last_line());
    }

    #[test]
    fn a_reply_before_the_end_is_spoken() {
        const LEAVER: &str = "# Leaver {#Leaver}

## @intro

Yes?

## @start

> Goodbye.

```
id: @exit
next: @end
```

Good day to you.

Come again.
";
        let host = host();
        let mut world = World::new();
        let leaver = speaker(&mut world, &host, &[LEAVER]);
        assert!(open_conversation(&mut world, &host, leaver));
        assert!(!world.resource::<OpenConversation>().goes_on());
        choose_exit(&mut world, &host);
        assert_eq!(spoken(&world).as_deref(), Some("Good day to you."));
        assert!(captions(&world).is_empty());
        next_line(&mut world);
        assert_eq!(spoken(&world).as_deref(), Some("Come again."));
        assert!(world.resource::<OpenConversation>().goes_on());
        assert!(world.get::<Talk>(leaver).unwrap().asked);
        next_line(&mut world);
        assert!(!world.contains_resource::<OpenConversation>());
        assert!(!world.get::<Talk>(leaver).unwrap().asked);
    }

    #[test]
    fn an_intro_can_end_the_conversation() {
        const BUSY: &str = "# Busy {#Busy}

## @intro

```
next: @end
```

Not now.
";
        let host = host();
        let mut world = World::new();
        let busy = speaker(&mut world, &host, &[BUSY]);
        assert!(open_conversation(&mut world, &host, busy));
        assert_eq!(spoken(&world).as_deref(), Some("Not now."));
        assert!(captions(&world).is_empty());
        next_line(&mut world);
        assert!(!world.contains_resource::<OpenConversation>());
    }

    /// What `player` reads.
    #[derive(Resource)]
    struct Player(Entity);

    fn read_player(vm: &mut ScriptVm) -> Result<StackValue, VMError> {
        Ok(StackValue::Entity(vm.world.resource::<Player>().0))
    }

    /// The player asks for an item and is given it, then is offered to hand it over, and does.
    #[test]
    fn options_give_and_take_items() {
        const KEEPER: &str = "# Keeper {#Keeper}

## @start

> Could I have some lunch?

```
effect: give_item(player, \"items.exem.json#Lunch\", 1)
```

> You can have your lunch back.

```
when: has_item(player, \"items.exem.json#Lunch\")
effect: take_item(player, \"items.exem.json#Lunch\", 1)
```
";
        let mut host = host();
        host.add_global_prop("player", read_player, ExprType::Entity);
        add_item_functions(&mut host);
        let mut world = World::new();
        let player = world.spawn_empty().id();
        world.insert_resource(Player(player));
        world.init_resource::<AppTypeRegistry>();
        world.init_resource::<ItemDefinitions>();
        let mut exemplars = Assets::<Exemplar>::default();
        let exemplar = exemplars.add(Exemplar(Arc::new(ExemplarData::new(
            InstanceKind::Item,
            Vec::new(),
        ))));
        world.insert_resource(exemplars);
        let lunch = item_definition(&mut world, "items.exem.json#Lunch");
        UpdateAspects {
            exemplar,
            finish: (),
        }
        .apply(world.entity_mut(lunch));

        let keeper = speaker(&mut world, &host, &[KEEPER]);
        assert!(open_conversation(&mut world, &host, keeper));
        assert_eq!(captions(&world), ["Could I have some lunch?", "Goodbye."]);
        choose(&mut world, &host, 0);
        assert_eq!(entries_of(&world, player, lunch).len(), 1);
        assert_eq!(
            captions(&world),
            [
                "(Could I have some lunch?)",
                "You can have your lunch back.",
                "Goodbye."
            ]
        );
        choose(&mut world, &host, 1);
        assert!(entries_of(&world, player, lunch).is_empty());
        assert_eq!(captions(&world), ["(Could I have some lunch?)", "Goodbye."]);
    }

    #[test]
    fn a_failing_when_skips_its_intro() {
        let host = host();
        let mut world = World::new();
        let guard = speaker(&mut world, &host, &[BASE, QUEST]);
        assert!(open_conversation(&mut world, &host, guard));
        assert_eq!(lines(&world), ["Something I can do for you?"]);
        // Only one conversation at a time.
        assert!(!open_conversation(&mut world, &host, guard));
    }
}
