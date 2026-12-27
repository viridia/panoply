//! The mark at the right end of a foe's health bar ([combat.md](../../../docs/combat.md), Statuses
//! on foes): what the player can do to him now. One at most, the first of [`FoeMark`]'s that holds.

use bevy::{annotations::Step, prelude::*};

/// What a foe can be marked with, the most urgent first.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoeMark {
    /// He is left open to a skill that needs it, whose slot lights as the mark appears.
    Open,
}

/// How the mark looks and moves, tuned live in the inspector. Lengths are logical pixels.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct FoeMarkStyle {
    /// Its height; its width follows the drawing's proportions.
    #[reflect(@Step(1.0))]
    pub size: f32,
    /// From the bar's end to the mark.
    #[reflect(@Step(0.5))]
    pub gap: f32,
    /// How far its middle is above the bar's end.
    #[reflect(@Step(0.5))]
    pub rise: f32,
    /// How much larger it is as it appears, as a share of its size.
    #[reflect(@Step(0.05))]
    pub pop: f32,
    /// How long it takes to settle, in seconds.
    #[reflect(@Step(0.05))]
    pub pop_secs: f32,
}

impl Default for FoeMarkStyle {
    fn default() -> Self {
        Self {
            size: 26.0,
            gap: 3.0,
            rise: 4.0,
            pop: 0.8,
            pop_secs: 0.3,
        }
    }
}

/// The marks' images.
#[derive(Resource, Default)]
pub(crate) struct FoeMarkImages {
    open: Handle<Image>,
}

impl FoeMarkImages {
    pub fn image(&self, mark: FoeMark) -> Handle<Image> {
        match mark {
            FoeMark::Open => self.open.clone(),
        }
    }
}

pub(crate) fn load_mark_images(asset_server: Res<AssetServer>, mut images: ResMut<FoeMarkImages>) {
    images.open = asset_server.load("icons/effects/opening.png");
}

/// The node that shows `actor`'s mark.
#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct FoeMarkIcon {
    pub actor: Entity,
    pub mark: FoeMark,
    /// How long it has shown, in seconds.
    age: f32,
}

/// The mark's node, for a parent in which the bar's right end is at `bar_end`.
pub(crate) fn spawn_mark(
    commands: &mut Commands,
    images: &FoeMarkImages,
    actor: Entity,
    mark: FoeMark,
    style: &FoeMarkStyle,
    bar_end: Vec2,
) -> Entity {
    commands
        .spawn((
            Name::new("NameplateMark"),
            FoeMarkIcon {
                actor,
                mark,
                age: 0.0,
            },
            ImageNode::new(images.image(mark)),
            Node {
                position_type: PositionType::Absolute,
                left: px(bar_end.x + style.gap),
                top: px(bar_end.y - style.rise - style.size * 0.5),
                height: px(style.size),
                ..default()
            },
            UiTransform::from_scale(Vec2::splat(pop_scale(style, 0.0))),
            Pickable::IGNORE,
        ))
        .id()
}

/// How large a mark is `age` seconds after it appeared, from its largest down to 1.
fn pop_scale(style: &FoeMarkStyle, age: f32) -> f32 {
    let settled = (age / style.pop_secs.max(f32::EPSILON)).clamp(0.0, 1.0);
    1.0 + style.pop * (1.0 - EaseFunction::CubicOut.sample_clamped(settled))
}

/// Settles each mark to its size once it has appeared.
pub(crate) fn settle_marks(
    time: Res<Time>,
    style: Res<FoeMarkStyle>,
    mut marks: Query<(&mut FoeMarkIcon, &mut UiTransform)>,
) {
    for (mut icon, mut transform) in &mut marks {
        if icon.age <= style.pop_secs {
            icon.age += time.delta_secs();
            transform.scale = Vec2::splat(pop_scale(&style, icon.age));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_settles_to_its_size() {
        let style = FoeMarkStyle::default();
        assert_eq!(pop_scale(&style, 0.0), 1.0 + style.pop);
        let halfway = pop_scale(&style, style.pop_secs * 0.5);
        assert!(halfway > 1.0 && halfway < 1.0 + style.pop);
        assert_eq!(pop_scale(&style, style.pop_secs * 2.0), 1.0);
    }
}
