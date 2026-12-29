use bevy::{
    app::Propagate,
    picking::{hover::Hovered, PickingSystems},
    prelude::*,
    transform::TransformSystems,
};
use bevy_action_map::prelude::*;
use panoply_core::{
    no_screen, realm_physics::realm_physics_system, viewpoint::goto_location, GameMode, GameScreen,
    Realm, Viewpoint,
};
use panoply_exemplar::{
    CatalogEntryAppExt, CatalogServer, Exemplar, InstanceAspects, ScriptComponentAppExt,
    UpdateAspects,
};
use panoply_items::StartingContents;
use panoply_saga::SagaHostBuilder;
use panoply_scenery::CutawaySystems;

mod action_bar;
mod actor_animation;
mod actor_aspect;
mod actor_bump;
mod actor_colors;
mod actor_control;
mod actor_cutaways;
mod actor_doors;
mod actor_features;
mod actor_model;
mod actor_parking;
mod actor_physics;
mod actor_portals;
mod actor_probe;
mod actor_reset;
mod actor_route;
mod actor_slots;
mod actor_travel;
mod actor_wield;
mod applied_status;
mod arrival;
mod character_menu;
mod clip_sounds;
mod combat_circle;
mod combat_clock;
mod combat_cries;
mod combat_log;
mod combat_moves;
mod combat_restart;
mod combat_rules;
mod combat_skill;
mod combat_stance;
mod container_screen;
mod entry_rows;
mod flinch;
mod foe_mark;
mod health;
mod health_gauge;
mod health_meter;
mod hit_reaction;
mod interaction_approach;
mod nameplate;
mod player_skills;
mod portrait;
mod portrait_frame;
mod precinct_actors;
mod quests_tab;
mod script_player;
mod skill_forecast;
mod talk;
mod target;
mod threat;
mod trial;
mod wind_up_orbs;
mod world_pick;

pub use action_bar::{
    ActionBar, ActionBarStyle, BarPeek, BarSlot, CombatControl, PeekActionBar, SlotGradient,
    SlotState, UseBarSlot1, UseBarSlot2, UseBarSlot3, UseBarSlot4, UseBarSlot5, UseBarSlot6,
};
pub use actor_animation::{ActorAnimationState, ActorArmature, ActorIdle, PlayClip};
pub use actor_aspect::{ActorScale, Ally, ClipsFile, CollisionSize, Skin};
pub use actor_bump::{actor_weight, ActorFooting};
pub use actor_control::{
    angle_between, ActorIntent, Pace, PlayerActor, PlayerControl, PlayerFast, PlayerInteract,
    PlayerTurn, PlayerWalk,
};
pub use actor_doors::{DoorWork, RouteSteps};
pub use actor_features::ActorFeature;
pub use actor_model::*;
pub use actor_parking::{ActorParking, ParkingPose, ParkingStep};
pub use actor_physics::{capsule, ActorHeld, ActorMotion, ActorResting};
pub use actor_probe::{foe_arc_reach, probe_box};
pub use actor_route::RouteTo;
pub use actor_travel::{
    faces, heading_toward, rounded, ActionFailed, ActionFinished, TravelTo, TurnTo, FACING_DISTANCE,
};
pub use actor_wield::{WieldedBy, WieldedItem, Wielding};
pub use applied_status::{AppliedStatus, LeftOpen, StatusOf, Statuses};
pub use arrival::add_arrived;
pub use character_menu::{
    CharacterMenu, CharacterMenuControl, CharacterMenuMode, InventoryRow, ToggleItems, ToggleParty,
    ToggleQuests, ToggleSkills,
};
pub use clip_sounds::{ClipSound, ClipSounds};
pub use combat_circle::{CircleStand, Engaged, VacantPlace};
pub use combat_clock::{pass_beat, CombatClock};
pub use combat_cries::{CombatCries, CrySound, CryStyle};
pub use combat_log::{
    BlowSoftening, CombatEvent, CombatLog, CombatLogEntry, LoggedActor, SkillRefusal,
};
pub use combat_moves::{CombatMove, CombatMoves, CombatRng, LandedBlow, WindUp};
pub use combat_restart::start_fight_over;
pub use combat_rules::{ActiveCombatRules, CircleRules, CombatRules};
pub use combat_skill::{
    intercept_blow, ActorStatus, BlowInterceptor, BlowLine, BlowSwing, CombatSkill, FightOccasion,
    SkillBook, SkillClip, SkillEffect, SkillPrice, SkillTarget, SkillTrigger, StatusBearer,
    StatusEnd,
};
pub use container_screen::{ContainerRow, ContainerScreen, OpenContainerScreen};
pub use flinch::{Flinch, FlinchStyle};
pub use foe_mark::{FoeMark, FoeMarkIcon, FoeMarkStyle};
pub use health::{Damage, DamageCause, Health, HealthMax, HealthState};
pub use health_gauge::{GaugeWave, HealthGaugeStyle};
pub use health_meter::{HealthBarStyle, HealthMeter};
pub use hit_reaction::{BodySide, DamageTaken, HitReaction, UnseenBlow, UnseenBlows};
pub use nameplate::NameplateStyle;
pub use player_skills::{PlayerSkills, QueuedSkill, SkillCooldown, SkillWindUp};
pub use portrait::{
    ActorPortrait, PortraitCopy, PortraitFraming, PortraitImage, PortraitLight, PortraitReady,
    PortraitSide, PortraitStyle, PortraitUpdates,
};
pub use portrait_frame::{corner_node, HaloScheme, PortraitFrame, PortraitFrameStyle};
pub use precinct_actors::{HomePrecinct, PlacedAs, PrecinctActors};
pub use script_player::ScriptPlayer;
pub use skill_forecast::forecast_blows;
pub use talk::{add_talk, Talk};
pub use target::{
    ClearTarget, PlayerTarget, TargetChoice, TargetControl, TargetNext, TargetPrevious,
    TargetStyle, ATTACK_INTERACTION, TARGET_RANGE,
};
pub use threat::{CombatMode, PlayerThreat, THREAT_FAR, THREAT_NEAR};
pub use trial::{add_trial_commands, ArenaTrial, FightOrder, TrialFoe};
pub use wind_up_orbs::{OrbGlass, WindUpOrbStyle, WindUpOrbs};
pub use world_pick::WorldCursors;

use self::actor_animation::{animate_actor_state, bind_actor_skeleton, build_actor_graph};
use self::actor_bump::bump_actors;
use self::actor_colors::{color_actor_part, ActorMaterials};
use self::actor_control::{drive_player, follow_player, goto_player, hold_actors};
use self::actor_cutaways::{choose_player_cutaways, hide_cut_away_actors};
use self::actor_doors::{follow_route_steps, work_doors};
use self::actor_features::{bind_actor_feature, spawn_actor_features};
use self::actor_parking::park_actors;
use self::actor_physics::{
    interpolate_actors, move_actors, place_actor_colliders, start_actor_physics,
};
use self::actor_portals::cross_portals;
use self::actor_probe::{
    clear_probed_interaction, probe_interaction, spawn_interaction_prompt, update_interaction_key,
    update_interaction_prompt, InteractionKey, ProbedInteraction,
};
use self::actor_route::{
    end_route, plan_routes, replace_route, replan_blocked, start_route_budget, RouteQueue,
};
use self::actor_travel::{travel_actors, turn_actors};
use self::actor_wield::{attach_wielded_items, take_up_wielded_items};
use self::clip_sounds::{load_clip_sounds, play_clip_sound, set_clip_sounds};
use self::combat_clock::{end_approach, hold_to_beats, run_combat_clock};
use self::combat_rules::{follow_combat_rules, load_combat_rules};
use self::combat_skill::{follow_skills, load_skills};
use self::interaction_approach::{
    fixture_clicked, follow_interaction_approach, forget_interaction_approach, InteractionApproach,
};
use self::precinct_actors::{
    mark_precinct_actors, put_back_precinct_actors, spawn_precinct_actors,
};
use self::world_pick::{pick_world, spawn_world_backstop};

use self::actor_aspect::{Armature, ClipNames, Colors, Features, WieldedItems};

/// A character: the player, an NPC or a monster.
#[derive(Debug, Component)]
#[require(Hovered)]
pub struct Actor {
    /// The actor's archetype.
    pub exemplar: Handle<Exemplar>,
    /// The realm the actor is in.
    pub realm: Entity,
}

/// Marks an actor whose aspects need applying from its exemplar.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct ActorRebuildAspects;

/// Marks an actor whose body needs spawning, after its aspects changed.
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct ActorRebuildModels;

pub struct ActorsPlugin;

impl Plugin for ActorsPlugin {
    fn build(&self, app: &mut App) {
        app.register_catalog_entry::<ClipSounds>()
            .add_systems(Startup, load_clip_sounds)
            .add_systems(Update, set_clip_sounds)
            .add_observer(play_clip_sound)
            .register_catalog_entry::<CombatRules>()
            .register_catalog_entry::<CombatSkill>()
            .register_catalog_entry::<ActorStatus>()
            .init_resource::<SkillBook>()
            .add_systems(Startup, load_skills)
            .add_systems(Update, follow_skills)
            .register_type::<StatusOf>()
            .register_type::<Statuses>()
            .register_type::<AppliedStatus>()
            .register_type::<LeftOpen>()
            .register_type::<CombatMoves>()
            .register_type::<WindUp>()
            .register_type::<LandedBlow>()
            .register_type::<CombatClock>()
            .register_type::<Engaged>()
            .register_type::<CircleStand>()
            .register_type::<VacantPlace>()
            .init_resource::<combat_restart::CombatBeganAt>()
            .add_systems(Update, combat_restart::note_where_combat_begins)
            .init_resource::<ActiveCombatRules>()
            .init_resource::<CombatClock>()
            .register_type::<PlayerSkills>()
            .init_resource::<PlayerSkills>()
            .init_resource::<CombatRng>()
            .add_systems(Startup, load_combat_rules)
            .add_systems(Update, follow_combat_rules)
            // Only in play, which a screen's state implies, and with no screen open.
            .add_systems(
                FixedUpdate,
                (
                    combat_circle::order_circle,
                    end_approach,
                    run_combat_clock,
                    player_skills::follow_foe_approached
                        .run_if(any_with_component::<player_skills::StrikeApproach>),
                    follow_interaction_approach.run_if(any_with_component::<InteractionApproach>),
                )
                    .chain()
                    .before(replan_blocked)
                    .run_if(in_state(GameScreen::None)),
            )
            .register_type::<Armature>()
            .register_type::<ClipNames>()
            .register_type::<Skin>()
            .register_type::<CollisionSize>()
            .register_type::<ActorScale>()
            .register_type::<HomePrecinct>()
            .register_type::<PrecinctActors>()
            .register_type::<ActorMotion>()
            .register_type::<ActorResting>()
            .register_type::<ActorHeld>()
            .register_type::<ActorParking>()
            .register_type::<ActorIntent>()
            .register_type::<ActorFooting>()
            .register_type::<TravelTo>()
            .register_type::<RouteTo>()
            .register_type::<TurnTo>()
            .register_type::<DoorWork>()
            .register_type::<Pace>()
            .register_type::<PlayClip>()
            .register_type::<ActorAnimationState>()
            .register_type::<ActorIdle>()
            .register_type::<Colors>()
            .register_type::<Features>()
            .register_type::<Ally>()
            .register_type::<WieldedItems>()
            .register_type::<Health>()
            .register_type::<HealthMax>()
            .register_type::<HealthState>()
            .register_type::<UnseenBlows>()
            .register_type::<HitReaction>()
            .add_observer(hit_reaction::hold_back_blow)
            .add_observer(hit_reaction::sound_blow)
            .add_systems(
                Update,
                hit_reaction::connect_blows
                    .before(health_meter::follow_health)
                    .before(combat_stance::take_combat_stance),
            )
            .add_systems(OnExit(GameMode::Play), hit_reaction::forget_blows)
            .register_type::<Flinch>()
            .register_type::<FlinchStyle>()
            .init_resource::<FlinchStyle>()
            .add_systems(
                Update,
                flinch::swing_flinches.after(hit_reaction::connect_blows),
            )
            // After `AnimationApply`, which runs before `PostUpdate`, has posed the bones.
            .add_systems(
                PostUpdate,
                flinch::bend_flinching.before(TransformSystems::Propagate),
            )
            .register_script_component::<Health, HealthState>("health")
            .register_script_component::<Health, HealthMax>("health_max")
            .add_context::<PlayerControl>(|context| {
                // In editing the same keys drive the free camera (`ViewpointControl`).
                // Only in play, which a screen's state implies, and with no screen open.
                context.active_in_state(GameScreen::None);
                context.bind::<PlayerWalk>(AxisButtons::new(KeyCode::KeyS, KeyCode::KeyW));
                context.bind::<PlayerWalk>(AxisButtons::new(KeyCode::ArrowDown, KeyCode::ArrowUp));
                context.bind::<PlayerTurn>(AxisButtons::new(KeyCode::KeyA, KeyCode::KeyD));
                context.bind::<PlayerTurn>(AxisButtons::left_right());
                context.bind::<PlayerFast>(KeyCode::ShiftLeft);
                context.bind::<PlayerFast>(KeyCode::ShiftRight);
                context.bind::<PlayerInteract>(KeyCode::KeyE).press();
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((Name::new("PlayerControl"), PlayerControl));
            })
            .init_resource::<ProbedInteraction>()
            .init_resource::<InteractionKey>()
            .init_resource::<WorldCursors>()
            .add_systems(Startup, (spawn_interaction_prompt, spawn_world_backstop))
            .add_systems(
                PreUpdate,
                pick_world
                    .in_set(PickingSystems::Backend)
                    .run_if(in_state(GameMode::Play)),
            )
            .add_systems(
                PostUpdate,
                (
                    choose_player_cutaways
                        .after(TransformSystems::Propagate)
                        .before(CutawaySystems),
                    hide_cut_away_actors.in_set(CutawaySystems),
                ),
            )
            .add_systems(OnEnter(GameMode::Play), follow_player)
            .add_systems(
                OnExit(GameMode::Play),
                (
                    clear_probed_interaction,
                    forget_interaction_approach,
                    put_back_precinct_actors,
                ),
            )
            .add_observer(actor_reset::reset_precinct_actors)
            .add_observer(actor_reset::reset_player)
            .add_observer(actor_reset::reset_combat)
            .add_observer(fixture_clicked)
            .add_systems(
                Update,
                (
                    update_interaction_key.run_if(resource_changed::<PromptGeneration>),
                    update_interaction_prompt,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                goto_player
                    .after(goto_location)
                    .run_if(in_state(GameMode::Play)),
            )
            .add_systems(
                Update,
                (
                    spawn_player,
                    mark_precinct_actors,
                    spawn_precinct_actors,
                    rebuild_changed_actor_aspects,
                    update_actor_aspects,
                    rebuild_reloaded_actors,
                    spawn_actor_bodies,
                    spawn_actor_body_scenes,
                    build_actor_graph,
                    attach_wielded_items,
                    start_actor_physics,
                    drive_player,
                    probe_interaction.run_if(in_state(GameScreen::None)),
                    combat_stance::take_combat_stance,
                    animate_actor_state,
                )
                    .chain(),
            )
            .add_systems(
                FixedUpdate,
                (
                    // Body actions, held while a screen is open.
                    (
                        replan_blocked,
                        plan_routes,
                        follow_route_steps,
                        work_doors,
                        travel_actors,
                        turn_actors,
                    )
                        .chain()
                        .run_if(no_screen),
                    hold_to_beats,
                    hold_actors.run_if(not(no_screen)),
                    bump_actors,
                    move_actors,
                    cross_portals.run_if(in_state(GameMode::Play)),
                    park_actors.run_if(no_screen),
                    place_actor_colliders,
                )
                    .chain()
                    .after(realm_physics_system),
            )
            .add_systems(
                RunFixedMainLoop,
                (
                    start_route_budget.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
                    interpolate_actors.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
                ),
            )
            .init_resource::<ActorMaterials>()
            .init_resource::<RouteQueue>()
            .add_observer(replace_route)
            .add_observer(end_route)
            .add_observer(bind_actor_skeleton)
            .add_observer(spawn_actor_features)
            .add_observer(bind_actor_feature)
            .add_observer(take_up_wielded_items)
            .add_observer(color_actor_part);
        app.add_plugins((
            portrait::PortraitPlugin,
            portrait_frame::PortraitFramePlugin,
            target::TargetPlugin,
            action_bar::ActionBarPlugin,
            combat_log::CombatLogPlugin,
            combat_cries::CombatCriesPlugin,
            threat::ThreatPlugin,
            trial::TrialPlugin,
            nameplate::NameplatePlugin,
            health_gauge::HealthGaugePlugin,
            character_menu::CharacterMenuPlugin,
            quests_tab::QuestsTabPlugin,
            container_screen::ContainerScreenPlugin,
        ));
        world_pick::add_cursor_hiding(app);
        script_player::add_script_player(app);
        app.register_type::<Talk>();
        let host = &mut app
            .world_mut()
            .get_resource_mut::<SagaHostBuilder>()
            .expect("ActorsPlugin builds after SagaPlugin")
            .0;
        health::add_damage_command(host);
        player_skills::add_strike_command(host);
        target::add_target_commands(host);
        threat::add_threat_commands(host);
        trial::add_trial_commands(host);
        arrival::add_arrived(host);
        container_screen::add_show_contents(host);
        talk::add_talk(host);
    }
}

/// TODO(X46): a new game places the player and fills their inventory. Until then, the player's
/// actor drops from 2 m over the playground's ground level, near a table on a floor at 0, carrying
/// `PLAYER_CARRIES`, and the camera follows it.
const PLAYER_EXEMPLAR: &str = "exemplars/characters.exem.json#Farmer1";
const PLAYER_REALM: &str = "playground";
const PLAYER_POSITION: Vec3 = Vec3::new(37.0, 2.0, 47.0);
const PLAYER_WIELDS: &str = "exemplars/weapons.exem.json#Broadsword";
/// What the player carries: a stack, a few categories, and a note to read.
const PLAYER_CARRIES: &[(&str, u32)] = &[
    ("exemplars/items.exem.json#Drachma", 25),
    ("exemplars/items.exem.json#Linen", 3),
    ("exemplars/weapons.exem.json#Dagger", 1),
    ("exemplars/books.exem.json#FTP1", 1),
    ("exemplars/quest-items.exem.json#LoremIpsum", 1),
];

fn spawn_player(
    mut commands: Commands,
    mut exemplars: CatalogServer,
    mut viewpoint: ResMut<Viewpoint>,
    realms: Query<(Entity, &Realm)>,
    mut spawned: Local<bool>,
) {
    if *spawned {
        return;
    }
    let Some((realm_entity, realm)) = realms.iter().find(|(_, realm)| realm.name == PLAYER_REALM)
    else {
        return;
    };
    let Some(exemplar) = exemplars.get::<Exemplar>(PLAYER_EXEMPLAR) else {
        return;
    };
    let actor = commands.spawn(player_actor(
        exemplar,
        (realm_entity, realm),
        Transform::from_translation(PLAYER_POSITION),
    ));
    // A view already placed (the editor's saved view) stays there; entering play follows the actor.
    if viewpoint.position == Vec3::ZERO {
        viewpoint.follow = Some(actor.id());
    }
    *spawned = true;
}

/// The player's actor as a game starts it, standing at `transform` in `realm`, facing its way.
pub(crate) fn player_actor(
    exemplar: Handle<Exemplar>,
    realm: (Entity, &Realm),
    transform: Transform,
) -> impl Bundle {
    let (realm_entity, realm) = realm;
    (
        Name::new("Actor"),
        Actor {
            exemplar,
            realm: realm_entity,
        },
        PlayerActor,
        // Without a heading, the actor would turn to 0.
        ActorIntent {
            heading: transform.rotation.to_euler(EulerRot::YXZ).0,
            ..default()
        },
        InstanceAspects(vec![
            std::sync::Arc::new(WieldedItems(vec![PLAYER_WIELDS.to_owned()])),
            std::sync::Arc::new(StartingContents(
                PLAYER_CARRIES
                    .iter()
                    .map(|&(path, count)| (path.to_owned(), count))
                    .collect(),
            )),
        ]),
        ActorRebuildAspects,
        transform,
        Visibility::default(),
        Propagate(realm.layer.clone()),
    )
}

/// Applies the aspects again to each actor whose exemplar, or one it extends, changed: edited, or
/// reloaded from its file.
fn rebuild_changed_actor_aspects(
    mut commands: Commands,
    mut events: MessageReader<AssetEvent<Exemplar>>,
    actors: Query<(Entity, &Actor)>,
    exemplars: Res<Assets<Exemplar>>,
) {
    let changed: Vec<AssetId<Exemplar>> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    for (entity, actor) in &actors {
        let exemplar = actor.exemplar.id();
        if changed
            .iter()
            .any(|&id| Exemplar::chain_contains(&exemplars, exemplar, id))
        {
            commands.entity(entity).insert(ActorRebuildAspects);
        }
    }
}

fn update_actor_aspects(
    mut commands: Commands,
    query: Query<(Entity, &Actor), With<ActorRebuildAspects>>,
    server: Res<AssetServer>,
) {
    for (entity, actor) in query.iter() {
        if server.load_state(&actor.exemplar).is_loaded() {
            commands
                .entity(entity)
                .queue(UpdateAspects {
                    exemplar: actor.exemplar.clone(),
                    finish: ActorRebuildModels,
                })
                .remove::<ActorRebuildAspects>();
        }
    }
}
