//! Four portraits along the top, the player's, the target's and the actors' nearest it, over a
//! plain teal: for measuring what portraits cost and tuning their look ([`PortraitStyle`])
//! until the screens that show portraits exist. [`PortraitMockup`] frames them in the halo and
//! nameplate art, the figure masked to the halo, and saves them as PNGs, for designing the frame.

use std::path::PathBuf;

use bevy::{
    annotations::Step,
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use panoply_core::GAME_UI_FONT;
use panoply_exemplar::Exemplar;
use panoply_render::PortraitMaskMaterial;

use crate::{
    portrait::{ActorPortrait, PortraitImage, PortraitSide, PortraitUpdates},
    Actor, PlayerActor, PlayerTarget, PortraitStyle, Skin,
};

/// Whether the trial shows, and how its portraits update; set over BRP, or at launch by the
/// `PORTRAITS` environment variable (`once`, `every_frame` or `shared`).
#[derive(Resource, Reflect, Debug, Default)]
#[reflect(Resource)]
pub struct PortraitTrial {
    pub updates: Option<PortraitUpdates>,
}

/// For designing the portraits' frame: the trial's portraits in the halo and nameplate art of
/// `assets/widgets/`, each figure masked to its halo, and saving the portraits as PNGs to draw
/// over. Lengths are logical pixels; offsets are downward from the halo's center.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct PortraitMockup {
    /// Frames the portraits; without it they stand bare on the trial's teal.
    pub show: bool,
    /// Saves each portrait, unframed and with its transparency, as
    /// `target/portraits/<slot>-<exemplar>.png` under the working directory, then clears itself.
    pub save: bool,
    pub halo: MockupHalo,
    #[reflect(@Step(1.0))]
    pub halo_width: f32,
    /// Where the portrait's center is.
    #[reflect(@Step(1.0))]
    pub portrait_offset: f32,
    #[reflect(@Step(1.0))]
    pub nameplate_width: f32,
    /// Where the nameplate's center is.
    #[reflect(@Step(1.0))]
    pub nameplate_offset: f32,
    /// The actor's name on the nameplate, in the game UI's font.
    #[reflect(@Step(0.5))]
    pub name_size: f32,
    pub name_color: Color,
    /// Where the name's middle is, as a share of the nameplate's height from its top: the middle
    /// of the ribbon's front panel, which the curled ends hang below.
    #[reflect(@Step(0.01))]
    pub name_center: f32,
    /// The share of the nameplate's width the name may fill, between its curled ends. A longer
    /// name is squeezed to fit, down to [`MIN_NAME_SQUEEZE`] of its width, and overflows beyond.
    #[reflect(@Step(0.01))]
    pub name_room: f32,
}

/// The narrowest a name is squeezed to: below it the strokes look thin, not condensed.
pub const MIN_NAME_SQUEEZE: f32 = 0.7;

/// The halo art's color schemes.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MockupHalo {
    #[default]
    Tan,
    Slate,
}

impl Default for PortraitMockup {
    fn default() -> Self {
        Self {
            show: false,
            save: false,
            halo: MockupHalo::Tan,
            halo_width: 120.0,
            portrait_offset: 0.0,
            nameplate_width: 120.0,
            nameplate_offset: 42.0,
            name_size: 11.0,
            name_color: Color::BLACK,
            // Rows 12 to 56 of the art's 91.
            name_center: 0.37,
            name_room: 0.7,
        }
    }
}

/// The mockup's art. The mask is centered on the halo, as the two are drawn.
#[derive(Resource)]
struct MockupArt {
    tan: Handle<Image>,
    slate: Handle<Image>,
    mask: Handle<Image>,
    nameplate: Handle<Image>,
}

impl FromWorld for MockupArt {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            tan: assets.load("widgets/portrait-halo-tan.png"),
            slate: assets.load("widgets/portrait-halo-slate.png"),
            mask: assets.load("widgets/portrait-mask.png"),
            nameplate: assets.load("widgets/portrait-nameplate.png"),
        }
    }
}

/// The trial's row of portraits: how they update, the actors they show, in order, the target
/// they were started with, and the style.
#[derive(Component)]
struct PortraitTrialRoot {
    updates: PortraitUpdates,
    actors: Vec<Entity>,
    target: Option<Entity>,
    size: Vec2,
    pixels_per_point: f32,
    msaa: bool,
}

/// A portrait of the trial's, by its place in the row.
#[derive(Component)]
struct PortraitTrialSlot(usize);

/// The node a slot's portrait is shown in, between its halo and its nameplate.
#[derive(Component)]
struct TrialImage;

#[derive(Component)]
struct TrialHalo;

#[derive(Component)]
struct TrialNameplate;

/// The text on a nameplate: the name of the actor shown.
#[derive(Component)]
struct TrialName(Entity);

const PORTRAITS: usize = 4;

const SAVE_DIR: &str = "target/portraits";

/// A medium dull teal, against which the portraits' colors can be judged.
const TEAL: Srgba = Srgba::rgb(0.290, 0.451, 0.439);

pub(crate) struct PortraitTrialPlugin;

impl Plugin for PortraitTrialPlugin {
    fn build(&self, app: &mut App) {
        let updates = match std::env::var("PORTRAITS").as_deref() {
            Ok("once") => Some(PortraitUpdates::Once),
            Ok("every_frame") => Some(PortraitUpdates::EveryFrame),
            Ok("shared") => Some(PortraitUpdates::Shared),
            Ok(other) => {
                warn!("PORTRAITS={other}: expected once, every_frame or shared");
                None
            }
            Err(_) => None,
        };
        app.register_type::<PortraitTrial>()
            .register_type::<PortraitMockup>()
            .insert_resource(PortraitTrial { updates })
            .init_resource::<PortraitMockup>()
            .init_resource::<MockupArt>()
            .add_systems(
                Update,
                (
                    run_portrait_trial,
                    show_trial_portraits,
                    apply_mockup,
                    show_trial_names,
                    save_trial_portraits,
                )
                    .chain(),
            );
    }
}

/// Replaces the trial's portraits when the trial, the target or the portraits' size changes, once
/// the player is there, and while the player stands in for actors not yet loaded, when one arrives.
fn run_portrait_trial(
    mut commands: Commands,
    trial: Res<PortraitTrial>,
    style: Res<PortraitStyle>,
    target: Res<PlayerTarget>,
    roots: Query<(Entity, &PortraitTrialRoot)>,
    actors: Query<(Entity, &GlobalTransform, Has<PlayerActor>), (With<Actor>, With<Skin>)>,
) {
    let mut shown = false;
    for (entity, root) in &roots {
        let changed = Some(root.updates) != trial.updates
            || root.target != target.0
            || root.size != style.size
            || root.pixels_per_point != style.pixels_per_point
            || root.msaa != style.msaa;
        let stand_in = root.actors[1..].contains(&root.actors[0]);
        if changed
            || stand_in
                && trial_actors(&actors, target.0).is_some_and(|picked| picked != root.actors)
        {
            commands.entity(entity).despawn();
        } else {
            shown = true;
        }
    }
    let Some(updates) = trial.updates.filter(|_| !shown) else {
        return;
    };
    let Some(sources) = trial_actors(&actors, target.0) else {
        return;
    };
    commands
        .spawn((
            Name::new("PortraitTrial"),
            PortraitTrialRoot {
                updates,
                actors: sources.clone(),
                target: target.0,
                size: style.size,
                pixels_per_point: style.pixels_per_point,
                msaa: style.msaa,
            },
            Node {
                position_type: PositionType::Absolute,
                // Clear of the diagnostics in the top left corner.
                left: Val::Px(320.),
                top: Val::Px(8.),
                column_gap: Val::Px(8.),
                ..default()
            },
        ))
        .with_children(|root| {
            for (index, actor) in sources.into_iter().enumerate() {
                // `apply_mockup` lays the slot and its parts out.
                root.spawn((
                    Name::new("PortraitTrialSlot"),
                    PortraitTrialSlot(index),
                    ActorPortrait {
                        actor,
                        side: if index == 0 {
                            PortraitSide::Left
                        } else {
                            PortraitSide::Right
                        },
                        updates,
                    },
                    Node::default(),
                ))
                .with_children(|slot| {
                    // In drawing order: the halo, the figure, the nameplate over its foot.
                    slot.spawn((Name::new("TrialHalo"), TrialHalo, ImageNode::default()));
                    slot.spawn((Name::new("TrialImage"), TrialImage, Node::default()));
                    slot.spawn((
                        Name::new("TrialNameplate"),
                        TrialNameplate,
                        ImageNode::default(),
                    ))
                    .with_child((
                        Name::new("TrialName"),
                        TrialName(actor),
                        Text::default(),
                        TextFont {
                            font: FontSource::Family(GAME_UI_FONT.into()),
                            ..default()
                        },
                        TextLayout::no_wrap(),
                        // Measured at its own width, however wide; `show_trial_names` squeezes it.
                        Node {
                            flex_shrink: 0.,
                            ..default()
                        },
                        UiTransform::default(),
                    ));
                });
            }
        });
}

/// The actors the trial shows: the player, the target if there is one, then the actors nearest the
/// player, or `None` before the player is there. Too few actors about, and the player stands in for
/// the rest, so there are always four.
fn trial_actors(
    actors: &Query<(Entity, &GlobalTransform, Has<PlayerActor>), (With<Actor>, With<Skin>)>,
    target: Option<Entity>,
) -> Option<Vec<Entity>> {
    let (player, at, _) = actors.iter().find(|(_, _, player)| *player)?;
    let target = target.filter(|target| actors.contains(*target));
    let mut others: Vec<_> = actors
        .iter()
        .filter(|(entity, _, player)| !player && Some(*entity) != target)
        .map(|(entity, transform, _)| (transform.translation().distance(at.translation()), entity))
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(
        std::iter::once(player)
            .chain(target)
            .chain(others.into_iter().map(|(_, entity)| entity))
            .chain(std::iter::repeat(player))
            .take(PORTRAITS)
            .collect(),
    )
}

/// Shows each portrait, once drawn, through a mask material of its own, made again for a new image.
fn show_trial_portraits(
    mut commands: Commands,
    art: Res<MockupArt>,
    mut materials: ResMut<Assets<PortraitMaskMaterial>>,
    slots: Query<(&PortraitImage, &Children), (With<PortraitTrialSlot>, Changed<PortraitImage>)>,
    images: Query<(), With<TrialImage>>,
) {
    for (image, children) in &slots {
        for child in children.iter().filter(|child| images.contains(*child)) {
            let material = materials.add(PortraitMaskMaterial {
                mask_rect: Vec4::ZERO,
                portrait: image.0.clone(),
                mask: art.mask.clone(),
            });
            commands.entity(child).insert(MaterialNode(material));
        }
    }
}

/// Where a slot's parts lie, in logical pixels from the slot's top left corner.
struct MockupLayout {
    slot: Vec2,
    halo: Rect,
    portrait: Rect,
    mask: Rect,
    nameplate: Rect,
}

impl MockupLayout {
    /// The layout framed in the halo art, whose images' pixel sizes are given, or bare at the
    /// portrait's `size`, unmasked, without them.
    fn new(mockup: &PortraitMockup, size: Vec2, art: Option<[Vec2; 3]>) -> Self {
        let Some([halo, mask, nameplate]) = art.filter(|_| mockup.show) else {
            let portrait = Rect::from_corners(Vec2::ZERO, size);
            return Self {
                slot: size,
                halo: Rect::default(),
                portrait,
                mask: Rect::default(),
                nameplate: Rect::default(),
            };
        };
        let scale = mockup.halo_width / halo.x;
        let slot = halo * scale;
        let center = slot / 2.0;
        let nameplate = nameplate * mockup.nameplate_width / nameplate.x;
        Self {
            slot,
            halo: Rect::from_corners(Vec2::ZERO, slot),
            portrait: Rect::from_center_size(center + Vec2::Y * mockup.portrait_offset, size),
            mask: Rect::from_center_size(center, mask * scale),
            nameplate: Rect::from_center_size(
                center + Vec2::Y * mockup.nameplate_offset,
                nameplate,
            ),
        }
    }

    /// The mask's rectangle in the portrait's UV space, as `PortraitMaskMaterial` takes it.
    fn mask_rect(&self) -> Vec4 {
        if self.mask.is_empty() {
            return Vec4::ZERO;
        }
        let size = self.portrait.size();
        let corner = (self.mask.min - self.portrait.min) / size;
        let extent = self.mask.size() / size;
        Vec4::new(corner.x, corner.y, extent.x, extent.y)
    }
}

/// A node placed at `rect` in its parent, or hidden if `rect` is empty.
fn placed(rect: Rect) -> Node {
    Node {
        display: if rect.is_empty() {
            Display::None
        } else {
            Display::Flex
        },
        position_type: PositionType::Absolute,
        left: Val::Px(rect.min.x),
        top: Val::Px(rect.min.y),
        width: Val::Px(rect.width()),
        height: Val::Px(rect.height()),
        // The nameplate's name, centered on it.
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Lays out each slot, its halo, portrait and nameplate, and its portrait's mask, writing only what
/// differs, so that a slot spawned or an image loaded is laid out without a change to watch for.
#[allow(clippy::type_complexity)]
fn apply_mockup(
    mockup: Res<PortraitMockup>,
    style: Res<PortraitStyle>,
    art: Res<MockupArt>,
    images: Res<Assets<Image>>,
    mut materials: ResMut<Assets<PortraitMaskMaterial>>,
    mut slots: Query<(&mut Node, &mut BackgroundColor, &Children), With<PortraitTrialSlot>>,
    mut parts: Query<
        (
            &mut Node,
            Option<&mut ImageNode>,
            Option<&MaterialNode<PortraitMaskMaterial>>,
            Has<TrialHalo>,
            Has<TrialNameplate>,
        ),
        Without<PortraitTrialSlot>,
    >,
) {
    let halo = match mockup.halo {
        MockupHalo::Tan => &art.tan,
        MockupHalo::Slate => &art.slate,
    };
    let sizes = match [halo, &art.mask, &art.nameplate]
        .map(|handle| images.get(handle).map(|image| image.size().as_vec2()))
    {
        [Some(halo), Some(mask), Some(nameplate)] => Some([halo, mask, nameplate]),
        _ => None,
    };
    let layout = MockupLayout::new(&mockup, style.size, sizes);
    let background = if layout.halo.is_empty() {
        BackgroundColor(TEAL.into())
    } else {
        BackgroundColor(Color::NONE)
    };
    for (mut node, mut fill, children) in &mut slots {
        node.set_if_neq(Node {
            width: Val::Px(layout.slot.x),
            height: Val::Px(layout.slot.y),
            ..default()
        });
        fill.set_if_neq(background);
        for child in children {
            let Ok((mut node, image, material, is_halo, is_nameplate)) = parts.get_mut(*child)
            else {
                continue;
            };
            let (rect, art_image) = if is_halo {
                (layout.halo, Some(halo))
            } else if is_nameplate {
                (layout.nameplate, Some(&art.nameplate))
            } else {
                (layout.portrait, None)
            };
            node.set_if_neq(placed(rect));
            if let (Some(mut image), Some(art_image)) = (image, art_image) {
                if image.image != *art_image {
                    image.image = art_image.clone();
                }
            }
            let Some(material) = material else {
                continue;
            };
            let mask_rect = layout.mask_rect();
            let stale = materials
                .get(&material.0)
                .is_some_and(|material| material.mask_rect != mask_rect);
            if stale {
                if let Some(mut material) = materials.get_mut(&material.0) {
                    material.mask_rect = mask_rect;
                }
            }
        }
    }
}

/// Writes each nameplate's name in the mockup's size and color, raises it to the ribbon's front
/// panel, and squeezes it to the room the nameplate gives, by its width as last laid out.
fn show_trial_names(
    mockup: Res<PortraitMockup>,
    exemplars: Res<Assets<Exemplar>>,
    actors: Query<&Actor>,
    mut names: Query<(
        &TrialName,
        &mut Text,
        &mut TextFont,
        &mut TextColor,
        &mut UiTransform,
        &ComputedNode,
        &ChildOf,
    )>,
    nameplates: Query<&ComputedNode, With<TrialNameplate>>,
) {
    for (name, mut text, mut font, mut color, mut transform, node, parent) in &mut names {
        // Centered on the nameplate by its layout, so moved from there.
        let rise = nameplates.get(parent.parent()).map_or(0.0, |nameplate| {
            (mockup.name_center - 0.5) * nameplate.size().y * nameplate.inverse_scale_factor()
        });
        let translation = Val2::px(0.0, rise);
        if transform.translation != translation {
            transform.translation = translation;
        }
        let shown = actors
            .get(name.0)
            .ok()
            .and_then(|actor| Exemplar::display_name_of(&exemplars, &actor.exemplar))
            .unwrap_or_default();
        if text.0 != shown {
            text.0 = shown;
        }
        if font.font_size != FontSize::Px(mockup.name_size) {
            font.font_size = FontSize::Px(mockup.name_size);
        }
        color.set_if_neq(TextColor(mockup.name_color));
        let width = node.size().x * node.inverse_scale_factor();
        let room = mockup.nameplate_width * mockup.name_room;
        let squeeze = if width > 0.0 {
            (room / width).clamp(MIN_NAME_SQUEEZE, 1.0)
        } else {
            1.0
        };
        if transform.scale.x != squeeze {
            transform.scale = Vec2::new(squeeze, 1.0);
        }
    }
}

/// Saves each of the trial's portraits as a PNG when the mockup asks.
fn save_trial_portraits(
    mut commands: Commands,
    mut mockup: ResMut<PortraitMockup>,
    slots: Query<(&PortraitTrialSlot, &ActorPortrait, &PortraitImage)>,
    actors: Query<&Actor>,
) {
    if !mockup.save {
        return;
    }
    mockup.save = false;
    if let Err(error) = std::fs::create_dir_all(SAVE_DIR) {
        error!("Cannot make {SAVE_DIR}: {error}");
        return;
    }
    for (slot, portrait, image) in &slots {
        let exemplar = actors
            .get(portrait.actor)
            .ok()
            .and_then(|actor| actor.exemplar.path())
            .and_then(|path| path.label().map(str::to_owned))
            .unwrap_or_else(|| "actor".to_owned());
        let path = PathBuf::from(SAVE_DIR).join(format!("{}-{exemplar}.png", slot.0));
        commands.spawn(Screenshot::image(image.0.clone())).observe(
            move |captured: On<ScreenshotCaptured>| {
                // Bevy's `save_to_disk` drops the alpha channel, which the drawing program needs.
                let saved = captured
                    .image
                    .clone()
                    .try_into_dynamic()
                    .map_err(|error| error.to_string())
                    .and_then(|image| image.save(&path).map_err(|error| error.to_string()));
                match saved {
                    Ok(()) => info!("Saved {}", path.display()),
                    Err(error) => error!("Cannot save {}: {error}", path.display()),
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ART: [Vec2; 3] = [
        Vec2::new(370., 374.),
        Vec2::new(293., 297.),
        Vec2::new(367., 91.),
    ];

    #[test]
    fn the_mask_is_centered_on_the_halo_in_the_portraits_uv() {
        let mockup = PortraitMockup {
            show: true,
            portrait_offset: 10.0,
            ..default()
        };
        let layout = MockupLayout::new(&mockup, Vec2::new(82., 80.), Some(ART));
        let rect = layout.mask_rect();
        let center = (rect.xy() + rect.zw() / 2.0) * layout.portrait.size() + layout.portrait.min;
        assert!(
            center.distance(layout.halo.center()) < 1e-3,
            "{center} != {}",
            layout.halo.center()
        );
        assert!((rect.z * 82. - 120. * 293. / 370.).abs() < 1e-3);
    }

    #[test]
    fn a_bare_portrait_is_unmasked() {
        let layout = MockupLayout::new(&PortraitMockup::default(), Vec2::new(82., 80.), Some(ART));
        assert_eq!(layout.mask_rect(), Vec4::ZERO);
        assert_eq!(layout.slot, Vec2::new(82., 80.));
    }
}
