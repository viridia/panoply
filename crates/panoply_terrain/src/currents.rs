//! Water currents, as a parcel's water mesh carries them to the shader.

use bevy::prelude::*;

/// The currents that reach a parcel, written by whatever places them. Whoever changes them marks
/// the parcel [`ParcelWaterChanged`](crate::ParcelWaterChanged).
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct ParcelCurrents(pub Vec<CurrentSource>);

/// A current over an area of water: whole over the inner half of the area, then fading to nothing
/// at its edge.
#[derive(Clone, Debug, PartialEq)]
pub struct CurrentSource {
    /// The area's middle, in world x and z.
    pub center: Vec2,
    /// Which way it flows, in world x and z. Its length, 0 to 1, is how far it overcomes the still
    /// water's chop.
    pub flow: Vec2,
    pub area: CurrentArea,
}

/// The area of a [`CurrentSource`], around its center.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurrentArea {
    Circle {
        radius: f32,
    },
    /// Half the size of a rect along world x and z.
    Rect {
        half_size: Vec2,
    },
}

impl CurrentSource {
    /// Whether the current reaches any of `rect`, in world x and z. Near a circle's corners it may
    /// say so of a rect that the circle just misses.
    pub fn reaches(&self, rect: Rect) -> bool {
        let half_size = match self.area {
            CurrentArea::Circle { radius } => Vec2::splat(radius),
            CurrentArea::Rect { half_size } => half_size,
        };
        !rect
            .intersect(Rect::from_center_half_size(self.center, half_size))
            .is_empty()
    }

    /// How much of the current is felt at `point`, 0 to 1.
    fn weight(&self, point: Vec2) -> f32 {
        let offset = (point - self.center).abs();
        // 0 at the center, 1 at the edge.
        let out = match self.area {
            CurrentArea::Circle { radius } => offset.length() / radius.max(0.001),
            CurrentArea::Rect { half_size } => {
                (offset / half_size.max(Vec2::splat(0.001))).max_element()
            }
        };
        (2. * (1. - out)).clamp(0., 1.)
    }
}

impl ParcelCurrents {
    /// The current at `point`, in world x and z: the average of those felt there, by how much each
    /// is, so that overlapping ones are no stronger than the strongest. Where they are felt less
    /// than one whole current in all, it fades with them.
    pub fn at(&self, point: Vec2) -> Vec2 {
        let mut flow = Vec2::ZERO;
        let mut total = 0.;
        for source in &self.0 {
            let weight = source.weight(point);
            flow += source.flow * weight;
            total += weight;
        }
        flow / f32::max(total, 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(x: f32, flow: Vec2) -> CurrentSource {
        CurrentSource {
            center: Vec2::new(x, 0.),
            flow,
            area: CurrentArea::Circle { radius: 10. },
        }
    }

    #[test]
    fn a_current_is_whole_to_half_its_radius_and_gone_at_its_edge() {
        let currents = ParcelCurrents(vec![circle(0., Vec2::X)]);
        assert_eq!(currents.at(Vec2::ZERO), Vec2::X);
        assert_eq!(currents.at(Vec2::new(0., 5.)), Vec2::X);
        assert!(currents
            .at(Vec2::new(0., 7.5))
            .abs_diff_eq(Vec2::X * 0.5, 1e-5));
        assert_eq!(currents.at(Vec2::new(0., 10.)), Vec2::ZERO);
        assert_eq!(currents.at(Vec2::new(0., 20.)), Vec2::ZERO);
    }

    /// Alike, overlapping currents keep their strength; across each other, they turn; opposed, they
    /// leave still water.
    #[test]
    fn overlapping_currents_average() {
        let between = |other: Vec2| {
            ParcelCurrents(vec![circle(0., Vec2::X), circle(8., other)]).at(Vec2::new(4., 0.))
        };
        assert_eq!(between(Vec2::X), Vec2::X);
        assert_eq!(between(Vec2::Y), Vec2::splat(0.5));
        assert_eq!(between(Vec2::NEG_X), Vec2::ZERO);
    }

    #[test]
    fn a_rect_fades_toward_its_nearest_side() {
        let source = CurrentSource {
            center: Vec2::ZERO,
            flow: Vec2::X,
            area: CurrentArea::Rect {
                half_size: Vec2::new(10., 2.),
            },
        };
        assert!(source.reaches(Rect::new(9., 1., 20., 20.)));
        assert!(!source.reaches(Rect::new(11., 0., 20., 20.)));
        let currents = ParcelCurrents(vec![source]);
        assert_eq!(currents.at(Vec2::new(5., 1.)), Vec2::X);
        assert_eq!(currents.at(Vec2::new(5., 1.5)), Vec2::X * 0.5);
    }
}
