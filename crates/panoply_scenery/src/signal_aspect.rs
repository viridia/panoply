//! Signal bindings (D122): how a mechanism, such as a door, follows another instance's output, such
//! as a switch's `on`.

use bevy::{
    annotations::{DisplayName, ReadOnly},
    platform::collections::HashSet,
    prelude::*,
};
use panoply_exemplar::{
    annotations::{AspectIcon, Signal},
    *,
};
use panoply_precinct::{InstanceKey, KeyedInstances};
use panoply_saga::scripted;
use serde::{Deserialize, Serialize};

use crate::DoorState;

/// Names an output of another instance: a field marked `#[signal]` of one of its scripted aspects.
#[derive(Reflect, Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[reflect(opaque, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalBinding {
    /// The key of the instance.
    pub instance: InstanceKey,
    /// The key of its aspect, as `scripts::toggle_switch::ToggleSwitch`.
    pub aspect: String,
    /// The aspect's field.
    pub field: String,
}

/// A mechanism's one input, bound on the instance to the output it follows. A [`Door`] with one is
/// open exactly while the input is true, whatever else writes its state.
///
/// [`Door`]: crate::Door
#[derive(Component, Debug, Reflect, Clone, Default, Serialize, Deserialize)]
#[reflect(Aspect, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/route.png"))]
#[serde(default)]
pub struct SignalInput {
    /// The output it follows. Without one, the input is false.
    #[reflect(@DisplayName("Source"), @ReadOnly)]
    pub source: Option<SignalBinding>,
}

impl NativeAspect for SignalInput {
    type Config = (Self, SignalInputState);
    const KINDS: &'static [InstanceKind] = &[InstanceKind::Wall, InstanceKind::Fixture];
}

impl From<SignalInput> for (SignalInput, SignalInputState) {
    fn from(input: SignalInput) -> Self {
        (input, SignalInputState::default())
    }
}

/// The value of a [`SignalInput`], which formulas read as `self.signal_input.active`. It is worked
/// out from the source each frame, so a save does not hold it.
#[derive(Component, Debug, Reflect, Clone, Default, PartialEq)]
#[reflect(Component, Default)]
pub struct SignalInputState {
    /// Whether the source's output is true.
    pub active: bool,
}

/// Brings each input up to date with its source, before the frame's reactions read it. A binding
/// that names no output is logged once.
pub(crate) fn read_signals(
    world: &mut World,
    inputs: &mut QueryState<(Entity, &SignalInput, &SignalInputState)>,
    mut logged: Local<HashSet<SignalBinding>>,
) {
    let mut changed = Vec::new();
    for (entity, input, state) in inputs.iter(world) {
        let active = input.source.as_ref().is_some_and(|binding| {
            read_signal(world, binding).unwrap_or_else(|problem| {
                if logged.insert(binding.clone()) {
                    error!("The signal input of {entity} reads false: {problem}");
                }
                false
            })
        });
        if active != state.active {
            changed.push((entity, active));
        }
    }
    for (entity, active) in changed {
        if let Some(mut state) = world.get_mut::<SignalInputState>(entity) {
            state.active = active;
        }
    }
}

/// The value of the output `binding` names: false while its instance is not loaded, or its aspects
/// have yet to attach. An error says what the instance lacks.
fn read_signal(world: &World, binding: &SignalBinding) -> Result<bool, String> {
    let SignalBinding {
        instance,
        aspect,
        field,
    } = binding;
    let Some(source) = world.resource::<KeyedInstances>().get(instance) else {
        return Ok(false);
    };
    if !world.entity(source).contains::<OwnedAspects>() {
        return Ok(false);
    }
    let (declared, value) = [true, false]
        .into_iter()
        .filter_map(|state| scripted::get(world, source, aspect, state).1)
        .flat_map(|fields| fields.iter())
        .find(|(declared, _)| declared.name == *field)
        .ok_or_else(|| format!("instance {instance} has no {aspect}.{field}"))?;
    if !declared.attributes.contains::<Signal>() {
        return Err(format!("{aspect}.{field} is not marked #[signal]"));
    }
    value
        .downcast_ref::<bool>()
        .copied()
        .ok_or_else(|| format!("{aspect}.{field} is not a bool"))
}

/// Opens and shuts each door that has a signal input as the input says.
pub(crate) fn move_signalled_doors(mut doors: Query<(&SignalInputState, &mut DoorState)>) {
    for (input, mut door) in &mut doors {
        if door.open != input.active {
            door.open = input.active;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bevy::{
        ecs::system::EntityCommand,
        reflect::{
            serde::{TypedReflectDeserializer, TypedReflectSerializer},
            GetTypeRegistration, TypeRegistry,
        },
    };
    use panoply_saga::{compile_module, HostState, NoImports};
    use serde::de::DeserializeSeed;

    use super::*;
    use crate::Door;

    const SWITCH: &str = "scripts::toggle_switch::ToggleSwitch";

    fn binding(instance: InstanceKey, field: &str) -> SignalBinding {
        SignalBinding {
            instance,
            aspect: SWITCH.into(),
            field: field.into(),
        }
    }

    /// The game's own switch, declared by its module, at its defaults.
    fn switch() -> Arc<dyn Aspect> {
        let mut host = HostState::new();
        annotations::add_editor_attributes(&mut host);
        add_interaction_fields(&mut host);
        let module = futures_lite::future::block_on(compile_module(
            "scripts/toggle_switch.saga",
            include_str!("../../../assets/scripts/toggle_switch.saga"),
            &host,
            &mut NoImports,
        ))
        .unwrap()
        .share();
        Arc::new(ScriptedAspect::new(&module.aspects()[0], &TypeRegistry::new()).unwrap())
    }

    /// An app that runs the two systems.
    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<KeyedInstances>()
            .init_resource::<Assets<Exemplar>>()
            .add_systems(Update, (read_signals, move_signalled_doors).chain());
        app
    }

    /// Spawns an instance with aspects of its own and no exemplar.
    fn spawn(app: &mut App, aspects: Vec<Arc<dyn Aspect>>) -> Entity {
        let entity = app.world_mut().spawn_empty().id();
        attach(app, entity, aspects);
        entity
    }

    /// Makes `aspects` the entity's own, detaching any it had before.
    fn attach(app: &mut App, entity: Entity, aspects: Vec<Arc<dyn Aspect>>) {
        let mut entity = app.world_mut().entity_mut(entity);
        entity.insert(InstanceAspects(aspects));
        UpdateAspects {
            exemplar: Handle::default(),
            finish: (),
        }
        .apply(entity);
    }

    fn door(app: &mut App, source: Option<SignalBinding>) -> Entity {
        spawn(
            app,
            vec![Arc::new(Door::default()), Arc::new(SignalInput { source })],
        )
    }

    fn throw(app: &mut App, switch: Entity, on: bool) {
        scripted::get_mut(app.world_mut(), switch, SWITCH, true)
            .unwrap()
            .get_mut("on")
            .unwrap()
            .apply(&on);
    }

    fn open(app: &mut App, door: Entity) -> bool {
        app.update();
        app.world().get::<DoorState>(door).unwrap().open
    }

    #[test]
    fn a_door_follows_the_switch_it_is_bound_to() {
        let mut app = app();
        let key = InstanceKey::generate();
        // The door may load first.
        let door = door(&mut app, Some(binding(key, "on")));
        assert!(!open(&mut app, door));
        let switch = spawn(&mut app, vec![switch()]);
        app.world_mut().entity_mut(switch).insert(key);
        assert!(!open(&mut app, door));

        throw(&mut app, switch, true);
        assert!(open(&mut app, door));
        throw(&mut app, switch, false);
        assert!(!open(&mut app, door));

        // A source that goes reads false.
        throw(&mut app, switch, true);
        assert!(open(&mut app, door));
        app.world_mut().despawn(switch);
        assert!(!open(&mut app, door));
    }

    #[test]
    fn only_a_marked_output_is_read() {
        let mut app = app();
        let key = InstanceKey::generate();
        let source = spawn(&mut app, vec![switch()]);
        app.world_mut().entity_mut(source).insert(key);
        assert_eq!(read_signal(app.world(), &binding(key, "on")), Ok(false));
        assert!(read_signal(app.world(), &binding(key, "missing")).is_err());

        let mut host = HostState::new();
        annotations::add_editor_attributes(&mut host);
        let module = futures_lite::future::block_on(compile_module(
            "scripts/toggle_switch.saga",
            "aspect ToggleSwitch for Wall { state on: bool = true }",
            &host,
            &mut NoImports,
        ))
        .unwrap()
        .share();
        let unmarked = ScriptedAspect::new(&module.aspects()[0], &TypeRegistry::new()).unwrap();
        let unmarked_key = InstanceKey::generate();
        let source = spawn(&mut app, vec![Arc::new(unmarked)]);
        app.world_mut().entity_mut(source).insert(unmarked_key);
        let problem = read_signal(app.world(), &binding(unmarked_key, "on")).unwrap_err();
        assert!(problem.contains("#[signal]"), "{problem}");
    }

    #[test]
    fn detaching_the_input_frees_the_door() {
        let mut app = app();
        let door = door(&mut app, None);
        app.world_mut().get_mut::<DoorState>(door).unwrap().open = true;
        assert!(!open(&mut app, door));

        attach(&mut app, door, vec![Arc::new(Door::default())]);
        app.world_mut().get_mut::<DoorState>(door).unwrap().open = true;
        assert!(open(&mut app, door));
    }

    /// As a precinct file holds it: MessagePack, written and read through reflection.
    #[test]
    fn a_binding_round_trips_through_a_precinct_files_format() {
        let mut registry = TypeRegistry::new();
        registry.register::<SignalInput>();
        let registration = registry
            .get(SignalInput::get_type_registration().type_id())
            .unwrap();
        for source in [None, Some(binding(InstanceKey::generate(), "on"))] {
            let input = SignalInput { source };
            let bytes =
                rmp_serde::to_vec_named(&TypedReflectSerializer::new(&input, &registry)).unwrap();
            let read = TypedReflectDeserializer::new(registration, &registry)
                .deserialize(&mut rmp_serde::Deserializer::from_read_ref(&bytes))
                .unwrap();
            // As the loader does, onto the default.
            let mut loaded = SignalInput::default();
            loaded.apply(&*read);
            assert_eq!(loaded.source, input.source);
        }
    }
}
