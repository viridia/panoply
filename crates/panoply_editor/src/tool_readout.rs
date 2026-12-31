//! Where the floor, wall, fixture or actor tool would place something, the rect or terrain effect
//! tool's pointer is, or a drag of the instance gizmo has its instance, as text in the view's
//! bottom left corner, so that an instance can be put at coordinates decided beforehand.

use bevy::{color::palettes, prelude::*};
use panoply_core::ViewOverlay;

use crate::placement::PlacementDisplaySystems;

const FONT_SIZE: f32 = 16.0;

/// Where a placing tool would place what is chosen, after snapping and landing, or where the gizmo's
/// drag has its instance or path point, after snapping; `None` while a placing tool's pointer is
/// over nothing, or neither is in use. The tools set it.
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct ToolPlace(pub Option<ToolPoint>);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct ToolPoint {
    /// In the world's coordinates. For a drag of walls, floor or a rect, the middle of the tile or
    /// cell at the pointer's corner.
    pub position: Vec3,
    /// The size in x and z of the rectangle such a drag covers, in meters.
    pub size: Option<Vec2>,
}

impl ToolPoint {
    fn text(self) -> String {
        // Rounded first, and zero added, so nothing reads as -0.00.
        let Vec3 { x, y, z } = (self.position * 100.).round() / 100. + 0.;
        let place = format!("x {x:.2}  y {y:.2}  z {z:.2}");
        match self.size {
            Some(size) => format!("{place}  {} × {} m", size.x, size.y),
            None => place,
        }
    }
}

/// What is at the [`ToolPlace`], shown after it: the biome brush's biome there. A tool that sets it
/// clears it on its exit.
#[derive(Resource, Clone, PartialEq, Debug, Default)]
pub(crate) struct ToolPlaceName(pub Option<String>);

#[derive(Component)]
struct ToolReadout;

pub struct ToolReadoutPlugin;

impl Plugin for ToolReadoutPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToolPlace>()
            .init_resource::<ToolPlaceName>()
            .add_systems(Startup, spawn_readout)
            .add_systems(
                Update,
                show_readout.in_set(PlacementDisplaySystems).run_if(
                    resource_changed::<ToolPlace>.or_else(resource_changed::<ToolPlaceName>),
                ),
            );
    }
}

/// For the `OnExit` of a tool that sets `ToolPlace`.
pub(crate) fn clear_tool_place(mut place: ResMut<ToolPlace>) {
    place.set_if_neq(ToolPlace(None));
}

fn spawn_readout(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        Name::new("ToolReadout"),
        ToolReadout,
        ViewOverlay,
        Text::default(),
        TextFont {
            font: FontSource::Handle(asset_server.load("fonts/Rubik/Rubik-VariableFont_wght.ttf")),
            font_size: FontSize::Px(FONT_SIZE),
            ..default()
        },
        TextColor(palettes::basic::YELLOW.into()),
        Node {
            position_type: PositionType::Absolute,
            left: px(10),
            bottom: px(10),
            ..default()
        },
    ));
}

fn show_readout(
    place: Res<ToolPlace>,
    name: Res<ToolPlaceName>,
    mut readouts: Query<&mut Text, With<ToolReadout>>,
) {
    let place = place.0.map(ToolPoint::text).unwrap_or_default();
    for mut text in &mut readouts {
        text.0 = match &name.0 {
            Some(name) => format!("{place}  {name}"),
            None => place.clone(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_shows_to_the_centimeter() {
        let point = ToolPoint {
            position: Vec3::new(49.5, -0.001, 222.126),
            size: None,
        };
        assert_eq!(point.text(), "x 49.50  y 0.00  z 222.13");
    }

    #[test]
    fn a_wall_drag_shows_its_size() {
        let point = ToolPoint {
            position: Vec3::new(2.5, 0.02, 4.5),
            size: Some(Vec2::new(3., 1.)),
        };
        assert_eq!(point.text(), "x 2.50  y 0.02  z 4.50  3 × 1 m");
    }
}
