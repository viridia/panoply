//! Portraits framed ([portraits.md](../../../docs/portraits.md), Composition): the halo, the figure
//! masked to it, and the nameplate holding the actor's name. And play's two: the player's in the top
//! left corner, the target's in the top right.

use bevy::{annotations::Step, prelude::*};
use panoply_core::{GameMode, ViewOverlay, GAME_UI_FONT};
use panoply_exemplar::{interactions_of, Exemplar, OwnedAspects};
use panoply_render::PortraitMaskMaterial;

use crate::{
    health_gauge::HealthGauge,
    portrait::{ActorPortrait, PortraitImage, PortraitReady, PortraitSide, PortraitUpdates},
    Actor, PlayerActor, PlayerTarget, PortraitStyle, ATTACK_INTERACTION,
};

/// A portrait of `actor` in its halo, laid out by [`PortraitFrameStyle`] in the node it is on,
/// which it sizes, and hidden until the portrait is drawn. It shows one actor: another is shown by
/// another frame.
#[derive(Component, Debug, Clone)]
#[require(Node, Visibility = Visibility::Hidden)]
pub struct PortraitFrame {
    pub actor: Entity,
    pub side: PortraitSide,
    pub updates: PortraitUpdates,
    pub scheme: HaloScheme,
}

/// The halo's color scheme, by who the actor is to the player. Each halo is lit from the top
/// middle of the screen, so it is drawn for its side: the player's and the followers' for the left,
/// the rest for the right. None is mirrored.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HaloScheme {
    #[default]
    Tan,
    Bronze,
    Silver,
    Slate,
    SlateCrimson,
    SlateLime,
}

impl HaloScheme {
    const ALL: [Self; 6] = [
        Self::Tan,
        Self::Bronze,
        Self::Silver,
        Self::Slate,
        Self::SlateCrimson,
        Self::SlateLime,
    ];

    fn path(self) -> &'static str {
        match self {
            Self::Tan => "widgets/portrait-halo-tan.png",
            Self::Bronze => "widgets/portrait-halo-bronze.png",
            Self::Silver => "widgets/portrait-halo-silver.png",
            Self::Slate => "widgets/portrait-halo-slate.png",
            Self::SlateCrimson => "widgets/portrait-halo-slate-crimson.png",
            Self::SlateLime => "widgets/portrait-halo-slate-lime.png",
        }
    }

    /// The scheme of an actor: tan for the player, slate for one that is not friendly (D168),
    /// silver for the rest.
    pub fn of(player: bool, aspects: Option<&OwnedAspects>) -> Self {
        let hostile = aspects.is_some_and(|aspects| {
            interactions_of(aspects).any(|interaction| interaction.name() == ATTACK_INTERACTION)
        });
        if player {
            Self::Tan
        } else if hostile {
            Self::Slate
        } else {
            Self::Silver
        }
    }
}

/// Where a frame's parts lie, tuned live in the inspector. Lengths are logical pixels; offsets
/// are downward from the halo's center.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct PortraitFrameStyle {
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

impl Default for PortraitFrameStyle {
    fn default() -> Self {
        Self {
            halo_width: 138.0,
            portrait_offset: 0.0,
            nameplate_width: 138.0,
            nameplate_offset: 48.3,
            name_size: 12.0,
            name_color: Color::BLACK,
            // Rows 12 to 56 of the art's 91, the name's descenders allowed for.
            name_center: 0.40,
            name_room: 0.7,
        }
    }
}

/// The narrowest a name is squeezed to: below it the strokes look thin, not condensed.
pub const MIN_NAME_SQUEEZE: f32 = 0.7;

/// From the window's side to a corner's portrait, in logical pixels.
const CORNER_SIDE: f32 = 16.0;

/// From the window's top to a corner's portrait: below the location text's three lines.
const CORNER_TOP: f32 = 76.0;

/// The frame's art. The mask is centered on the halo, as the two are drawn.
#[derive(Resource)]
struct FrameArt {
    halos: [Handle<Image>; HaloScheme::ALL.len()],
    mask: Handle<Image>,
    nameplate: Handle<Image>,
}

impl FromWorld for FrameArt {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            halos: HaloScheme::ALL.map(|scheme| assets.load(scheme.path())),
            mask: assets.load("widgets/portrait-mask.png"),
            nameplate: assets.load("widgets/portrait-nameplate.png"),
        }
    }
}

impl FrameArt {
    fn halo(&self, scheme: HaloScheme) -> &Handle<Image> {
        &self.halos[scheme as usize]
    }
}

#[derive(Component)]
struct FrameHalo;

/// The node the figure is shown in, between the halo and the nameplate.
#[derive(Component)]
struct FrameFigure;

#[derive(Component)]
struct FrameNameplate;

/// The text on a nameplate: the name of the actor shown.
#[derive(Component)]
struct FrameName(Entity);

/// Marks play's portraits.
#[derive(Component)]
struct PlayPortrait;

pub(crate) struct PortraitFramePlugin;

impl Plugin for PortraitFramePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PortraitFrameStyle>()
            .init_resource::<PortraitFrameStyle>()
            .init_resource::<FrameArt>()
            .add_observer(build_frame)
            .add_systems(
                Update,
                (
                    show_play_portraits,
                    show_figures,
                    lay_out_frames,
                    name_frames,
                )
                    .chain(),
            );
    }
}

/// A node standing a portrait in the top corner of `side`, for a [`PortraitFrame`] over the view
/// (with [`ViewOverlay`]).
pub fn corner_node(side: PortraitSide) -> Node {
    let (left, right) = match side {
        PortraitSide::Left => (px(CORNER_SIDE), Val::Auto),
        PortraitSide::Right => (Val::Auto, px(CORNER_SIDE)),
    };
    Node {
        position_type: PositionType::Absolute,
        top: px(CORNER_TOP),
        left,
        right,
        ..default()
    }
}

/// Gives a new frame its portrait and its parts, in drawing order: the halo, the figure, the
/// nameplate over its foot, and the health gauge on the halo behind the head.
fn build_frame(add: On<Add<PortraitFrame>>, frames: Query<&PortraitFrame>, mut commands: Commands) {
    let Ok(frame) = frames.get(add.entity) else {
        return;
    };
    commands
        .entity(add.entity)
        .insert(ActorPortrait {
            actor: frame.actor,
            side: frame.side,
            updates: frame.updates,
        })
        .with_children(|parts| {
            parts.spawn((Name::new("PortraitHalo"), FrameHalo, ImageNode::default()));
            parts.spawn((Name::new("PortraitFigure"), FrameFigure, Node::default()));
            parts
                .spawn((
                    Name::new("PortraitNameplate"),
                    FrameNameplate,
                    ImageNode::default(),
                ))
                .with_child((
                    Name::new("PortraitName"),
                    FrameName(frame.actor),
                    Text::default(),
                    TextFont {
                        font: FontSource::Family(GAME_UI_FONT.into()),
                        ..default()
                    },
                    TextLayout::no_wrap(),
                    // Measured at its own width, however wide; `name_frames` squeezes it.
                    Node {
                        flex_shrink: 0.,
                        ..default()
                    },
                    UiTransform::default(),
                ));
            parts.spawn((
                Name::new("PortraitHealthGauge"),
                HealthGauge {
                    actor: frame.actor,
                    side: frame.side,
                },
            ));
        });
}

/// Play's portraits: the player's in the top left corner and the target's in the top right, each
/// replaced when its actor changes, its scheme following the actor.
fn show_play_portraits(
    mut commands: Commands,
    mode: Option<Res<State<GameMode>>>,
    target: Res<PlayerTarget>,
    player: Query<Entity, With<PlayerActor>>,
    actors: Query<(Has<PlayerActor>, Option<&OwnedAspects>), With<Actor>>,
    mut shown: Query<(Entity, &mut PortraitFrame), With<PlayPortrait>>,
) {
    let playing = mode.is_some_and(|mode| *mode.get() == GameMode::Play);
    let wanted = |side| match side {
        _ if !playing => None,
        PortraitSide::Left => player.single().ok(),
        PortraitSide::Right => target.0,
    };
    let scheme = |actor| {
        actors
            .get(actor)
            .map_or(HaloScheme::Silver, |(player, aspects)| {
                HaloScheme::of(player, aspects)
            })
    };
    let mut missing = vec![PortraitSide::Left, PortraitSide::Right];
    for (entity, mut frame) in &mut shown {
        if wanted(frame.side) != Some(frame.actor) {
            commands.entity(entity).despawn();
            continue;
        }
        missing.retain(|side| *side != frame.side);
        let scheme = scheme(frame.actor);
        if frame.scheme != scheme {
            frame.scheme = scheme;
        }
    }
    for side in missing {
        let Some(actor) = wanted(side) else {
            continue;
        };
        commands.spawn((
            Name::new("PlayPortrait"),
            PlayPortrait,
            ViewOverlay,
            corner_node(side),
            PortraitFrame {
                actor,
                side,
                updates: PortraitUpdates::Once,
                scheme: scheme(actor),
            },
        ));
    }
}

/// Shows each frame's figure, once drawn, through a mask material of its own, made again for a new
/// image.
fn show_figures(
    mut commands: Commands,
    art: Res<FrameArt>,
    mut materials: ResMut<Assets<PortraitMaskMaterial>>,
    frames: Query<(&PortraitImage, &Children), (With<PortraitFrame>, Changed<PortraitImage>)>,
    figures: Query<(), With<FrameFigure>>,
) {
    for (image, children) in &frames {
        for child in children.iter().filter(|child| figures.contains(*child)) {
            let material = materials.add(PortraitMaskMaterial {
                mask_rect: Vec4::ZERO,
                portrait: image.0.clone(),
                mask: art.mask.clone(),
            });
            commands.entity(child).insert(MaterialNode(material));
        }
    }
}

/// Where a frame's parts lie, in logical pixels from its top left corner.
struct FrameLayout {
    size: Vec2,
    portrait: Rect,
    mask: Rect,
    nameplate: Rect,
}

impl FrameLayout {
    /// The layout of a portrait of `size` in art whose halo, mask and nameplate are of the pixel
    /// sizes given.
    fn new(style: &PortraitFrameStyle, size: Vec2, [halo, mask, nameplate]: [Vec2; 3]) -> Self {
        let scale = style.halo_width / halo.x;
        let frame = halo * scale;
        let center = frame / 2.0;
        let nameplate = nameplate * style.nameplate_width / nameplate.x;
        Self {
            size: frame,
            portrait: Rect::from_center_size(center + Vec2::Y * style.portrait_offset, size),
            mask: Rect::from_center_size(center, mask * scale),
            nameplate: Rect::from_center_size(center + Vec2::Y * style.nameplate_offset, nameplate),
        }
    }

    fn halo(&self) -> Rect {
        Rect::from_corners(Vec2::ZERO, self.size)
    }

    /// The mask's rectangle in the portrait's UV space, as `PortraitMaskMaterial` takes it.
    fn mask_rect(&self) -> Vec4 {
        let size = self.portrait.size();
        let corner = (self.mask.min - self.portrait.min) / size;
        let extent = self.mask.size() / size;
        Vec4::new(corner.x, corner.y, extent.x, extent.y)
    }
}

/// A node placed at `rect` in its parent, its children centered.
fn placed(rect: Rect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x),
        top: px(rect.min.y),
        width: px(rect.width()),
        height: px(rect.height()),
        // The nameplate's name, centered on it.
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Lays out each frame and its parts, and its figure's mask, writing only what differs, so that a
/// frame spawned or an image loaded is laid out without a change to watch for. A frame shows once
/// its art has loaded and its portrait is drawn.
fn lay_out_frames(
    style: Res<PortraitFrameStyle>,
    portrait_style: Res<PortraitStyle>,
    art: Res<FrameArt>,
    images: Res<Assets<Image>>,
    mut materials: ResMut<Assets<PortraitMaskMaterial>>,
    mut frames: Query<(
        &PortraitFrame,
        &mut Node,
        &mut Visibility,
        Has<PortraitReady>,
        &Children,
    )>,
    mut parts: Query<
        (
            &mut Node,
            Option<&mut ImageNode>,
            Option<&MaterialNode<PortraitMaskMaterial>>,
            Has<FrameHalo>,
            Has<FrameNameplate>,
        ),
        // The gauge places itself.
        (Without<PortraitFrame>, Without<HealthGauge>),
    >,
) {
    for (frame, mut node, mut visibility, ready, children) in &mut frames {
        let halo = art.halo(frame.scheme);
        let sizes = [halo, &art.mask, &art.nameplate]
            .map(|handle| images.get(handle).map(|image| image.size().as_vec2()));
        let [Some(halo_size), Some(mask), Some(nameplate)] = sizes else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(if ready {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let layout = FrameLayout::new(&style, portrait_style.size, [halo_size, mask, nameplate]);
        let (width, height) = (px(layout.size.x), px(layout.size.y));
        if node.width != width || node.height != height {
            node.width = width;
            node.height = height;
        }
        for child in children {
            let Ok((mut node, image, material, is_halo, is_nameplate)) = parts.get_mut(*child)
            else {
                continue;
            };
            let (rect, art_image) = if is_halo {
                (layout.halo(), Some(halo))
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

/// Writes each nameplate's name, the nearest display name up its actor's exemplar chain, in the
/// style's size and color; raises it to the ribbon's front panel, and squeezes it to the room the
/// nameplate gives, by its width as last laid out.
fn name_frames(
    style: Res<PortraitFrameStyle>,
    exemplars: Res<Assets<Exemplar>>,
    actors: Query<&Actor>,
    mut names: Query<(
        &FrameName,
        &mut Text,
        &mut TextFont,
        &mut TextColor,
        &mut UiTransform,
        &ComputedNode,
        &ChildOf,
    )>,
    nameplates: Query<&ComputedNode, With<FrameNameplate>>,
) {
    for (name, mut text, mut font, mut color, mut transform, node, parent) in &mut names {
        // Centered on the nameplate by its layout, so moved from there.
        let rise = nameplates.get(parent.parent()).map_or(0.0, |nameplate| {
            (style.name_center - 0.5) * nameplate.size().y * nameplate.inverse_scale_factor()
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
        if font.font_size != FontSize::Px(style.name_size) {
            font.font_size = FontSize::Px(style.name_size);
        }
        color.set_if_neq(TextColor(style.name_color));
        let width = node.size().x * node.inverse_scale_factor();
        let room = style.nameplate_width * style.name_room;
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
        let style = PortraitFrameStyle {
            portrait_offset: 10.0,
            ..default()
        };
        let layout = FrameLayout::new(&style, Vec2::new(82., 80.), ART);
        let rect = layout.mask_rect();
        let center = (rect.xy() + rect.zw() / 2.0) * layout.portrait.size() + layout.portrait.min;
        let halo = layout.halo().center();
        assert!(center.distance(halo) < 1e-3, "{center} != {halo}");
        assert!((rect.z * 82. - style.halo_width * 293. / 370.).abs() < 1e-3);
    }
}
