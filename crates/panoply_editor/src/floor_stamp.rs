//! Stamping an outline into a precinct's floors, as boolean operations on their polygons: floors
//! of the stamped type that the outline meets join it, those of other types are cut by it, and
//! with no type, erasing, every floor is cut. So a tier's floors never overlap, and a cut may leave
//! a floor in pieces or with a hole.
//!
//! All of it is on a fixed-point grid, on which the quarter meters floors are drawn at are exact,
//! so floors cut by one outline meet along it with no gap.

use bevy::prelude::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay::Overlay, overlay_rule::OverlayRule},
    i_float::int::point::IntPoint,
    i_shape::int::shape::{IntContour, IntShapes},
};
use panoply_precinct::{FloorRegionSer, PrecinctAsset};
use panoply_scenery::PRECINCT_SIZE_F;

/// The fixed-point grid, about a millimeter.
const UNITS_PER_METER: f32 = 1024.;

/// The smallest area a floor or a hole keeps, in square meters: anything less is a sliver that
/// rounding left.
const MIN_AREA: f32 = 1e-4;

/// Stamps `outline`, in the precinct's coordinates and wound either way, into the floors of tier
/// `level`, as a floor of the type at `surface`, or with `None` erases what is under it. The part
/// outside the precinct is left out. Returns whether it changed anything.
pub(crate) fn stamp_floor(
    precinct: &mut PrecinctAsset,
    level: i32,
    outline: &[Vec2],
    surface: Option<String>,
) -> bool {
    let stamp = within_precinct(outline);
    let index = surface.as_deref().map(|path| {
        precinct
            .floor_type_index(path)
            .unwrap_or(precinct.floor_surfaces.len())
    });
    let floors = precinct
        .find_tier(level)
        .map(|tier| tier.pfloors.clone())
        .unwrap_or_default();

    // A floor left as it is keeps its place in the list, by which a tier's floors are matched to
    // their entities, and a changed one takes the place of the one it was, so that an edit
    // rebuilds few meshes. A cut floor's further pieces go at the end.
    let mut kept: Vec<FloorRegionSer> = Vec::with_capacity(floors.len() + 1);
    let mut pieces = Vec::new();
    let mut cut = false;
    let mut joined = stamp.clone();
    let mut joined_place = None;
    // The part of the stamp no floor of its own type covers yet.
    let mut uncovered = stamp.clone();
    for floor in floors {
        let shape = contours(&floor);
        if Some(floor.surface_index) == index {
            uncovered = overlay(&flatten(&uncovered), &shape, OverlayRule::Difference);
            // Shapes that meet make fewer together than apart.
            let apart = joined.len() + overlay(&shape, &[], OverlayRule::Union).len();
            let together = overlay(&flatten(&joined), &shape, OverlayRule::Union);
            if together.len() < apart {
                joined = together;
                joined_place.get_or_insert(kept.len());
            } else {
                kept.push(floor);
            }
        } else if overlay(&shape, &flatten(&stamp), OverlayRule::Intersect).is_empty() {
            kept.push(floor);
        } else {
            cut = true;
            let left = overlay(&shape, &flatten(&stamp), OverlayRule::Difference);
            let mut left = regions(floor.surface_index, left);
            kept.extend(left.next());
            pieces.extend(left);
        }
    }
    if !cut && (index.is_none() || uncovered.is_empty()) {
        return false;
    }

    if let (Some(index), Some(path)) = (index, surface) {
        if index == precinct.floor_surfaces.len() {
            precinct.add_floor_type(path);
        }
        let mut joined = regions(index, joined);
        if let Some(first) = joined.next() {
            kept.insert(joined_place.unwrap_or(kept.len()), first);
        }
        pieces.extend(joined);
    }
    kept.extend(pieces);
    let tier = match precinct.tiers.iter().position(|tier| tier.level == level) {
        Some(index) => &mut precinct.tiers[index],
        None => precinct.add_tier(level),
    };
    tier.pfloors = kept;
    true
}

/// The part of `outline`, which is convex, within the precinct, as a stamp of it fills.
pub(crate) fn clip_to_precinct(outline: &[Vec2]) -> Vec<Vec2> {
    within_precinct(outline)
        .first()
        .and_then(|shape| shape.first())
        .map(|contour| contour.iter().copied().map(to_meters).collect())
        .unwrap_or_default()
}

fn within_precinct(outline: &[Vec2]) -> IntShapes<i32> {
    let s = PRECINCT_SIZE_F;
    let precinct = [(0., 0.), (s, 0.), (s, s), (0., s)].map(Vec2::from);
    overlay(
        &[to_contour(outline)],
        &[to_contour(&precinct)],
        OverlayRule::Intersect,
    )
}

/// `subject` against `clip` by `rule`, without slivers. Each shape is its outer contour, of
/// positive area, as floors are wound, then its holes, of negative area.
fn overlay(
    subject: &[IntContour<i32>],
    clip: &[IntContour<i32>],
    rule: OverlayRule,
) -> IntShapes<i32> {
    let mut shapes = Overlay::from_subj_and_clip(subject, clip).overlay(rule, FillRule::NonZero);
    let solid = |contour: &IntContour<i32>| area(contour).abs() >= MIN_AREA;
    shapes.retain_mut(|shape| {
        let keep = shape.first().is_some_and(solid);
        shape.retain(solid);
        keep
    });
    shapes
}

/// Shapes as their contours: a hole's opposite winding still cuts it out under the non-zero rule.
fn flatten(shapes: &IntShapes<i32>) -> Vec<IntContour<i32>> {
    shapes.iter().flatten().cloned().collect()
}

/// A floor's outline, then its holes, each wound as [`overlay`] winds them.
fn contours(floor: &FloorRegionSer) -> Vec<IntContour<i32>> {
    let mut contours = vec![to_contour(&floor.poly)];
    contours.extend(floor.holes.iter().map(|hole| {
        let mut contour = to_contour(hole);
        contour.reverse();
        contour
    }));
    contours
}

/// Each of `shapes` as a floor of type `surface_index`.
fn regions(surface_index: usize, shapes: IntShapes<i32>) -> impl Iterator<Item = FloorRegionSer> {
    shapes.into_iter().filter_map(move |shape| {
        let mut rings = shape
            .into_iter()
            .map(|contour| contour.into_iter().map(to_meters).collect());
        Some(FloorRegionSer {
            surface_index,
            poly: rings.next()?,
            holes: rings.collect(),
        })
    })
}

/// A ring as a contour of positive area, without the repeat of its first point that faery closed
/// its floors with.
fn to_contour(ring: &[Vec2]) -> IntContour<i32> {
    let mut contour: IntContour<i32> = ring
        .iter()
        .map(|&p| {
            let p = (p * UNITS_PER_METER).round().as_ivec2();
            IntPoint::new(p.x, p.y)
        })
        .collect();
    contour.dedup();
    if contour.len() > 1 && contour.first() == contour.last() {
        contour.pop();
    }
    if area(&contour) < 0. {
        contour.reverse();
    }
    contour
}

fn to_meters(p: IntPoint<i32>) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32) / UNITS_PER_METER
}

/// A contour's area in square meters, negative for one wound as a hole.
fn area(contour: &[IntPoint<i32>]) -> f32 {
    let n = contour.len();
    let doubled: i64 = (0..n)
        .map(|i| {
            let (a, b) = (contour[i], contour[(i + 1) % n]);
            a.x as i64 * b.y as i64 - b.x as i64 * a.y as i64
        })
        .sum();
    doubled as f32 / (2. * UNITS_PER_METER * UNITS_PER_METER)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WOOD: &str = "catalog/floors.floor.json#Wood";
    const SLATE: &str = "catalog/floors.floor.json#Slate";

    fn rect(x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<Vec2> {
        vec![
            Vec2::new(x0, z0),
            Vec2::new(x1, z0),
            Vec2::new(x1, z1),
            Vec2::new(x0, z1),
        ]
    }

    fn stamp(precinct: &mut PrecinctAsset, outline: &[Vec2], surface: Option<&str>) -> bool {
        stamp_floor(precinct, 0, outline, surface.map(String::from))
    }

    fn ring_area(ring: &[Vec2]) -> f32 {
        let n = ring.len();
        let doubled: f32 = (0..n).map(|i| ring[i].perp_dot(ring[(i + 1) % n])).sum();
        doubled / 2.
    }

    /// Each floor of tier 0: its type, its area less its holes', and how many holes it has.
    fn floors(precinct: &PrecinctAsset) -> Vec<(&str, f32, usize)> {
        precinct
            .find_tier(0)
            .into_iter()
            .flat_map(|tier| &tier.pfloors)
            .map(|floor| {
                assert!(ring_area(&floor.poly) > 0., "{:?}", floor.poly);
                let holes: f32 = floor.holes.iter().map(|hole| ring_area(hole)).sum();
                assert!(holes <= 0., "{:?}", floor.holes);
                (
                    precinct.floor_surfaces[floor.surface_index].as_str(),
                    ring_area(&floor.poly) + holes,
                    floor.holes.len(),
                )
            })
            .collect()
    }

    #[test]
    fn floors_of_one_type_join_where_they_meet() {
        let mut precinct = PrecinctAsset::default();
        assert!(stamp(&mut precinct, &rect(0., 0., 2., 2.), Some(WOOD)));
        assert!(stamp(&mut precinct, &rect(10., 0., 12., 2.), Some(WOOD)));
        // Beside the first, sharing an edge.
        assert!(stamp(&mut precinct, &rect(2., 0., 4., 2.), Some(WOOD)));
        assert_eq!(floors(&precinct), [(WOOD, 8., 0), (WOOD, 4., 0)]);
        // The shared edge's points are gone.
        assert_eq!(precinct.tiers[0].pfloors[0].poly.len(), 4);
        // Meeting only at a corner, they stay apart.
        assert!(stamp(&mut precinct, &rect(4., 2., 5., 3.), Some(WOOD)));
        assert_eq!(floors(&precinct).len(), 3);
    }

    #[test]
    fn a_stamp_cuts_floors_of_other_types() {
        let mut precinct = PrecinctAsset::default();
        stamp(&mut precinct, &rect(0., 0., 6., 6.), Some(WOOD));
        // In the middle, it leaves a hole; across the whole, two pieces, the second at the end.
        assert!(stamp(&mut precinct, &rect(2., 2., 4., 4.), Some(SLATE)));
        assert_eq!(floors(&precinct), [(WOOD, 32., 1), (SLATE, 4., 0)]);
        assert!(stamp(&mut precinct, &rect(2., 0., 4., 6.), Some(SLATE)));
        assert_eq!(
            floors(&precinct),
            [(WOOD, 12., 0), (SLATE, 12., 0), (WOOD, 12., 0)]
        );
    }

    #[test]
    fn filling_a_hole_closes_it() {
        let mut precinct = PrecinctAsset::default();
        stamp(&mut precinct, &rect(0., 0., 6., 6.), Some(WOOD));
        assert!(stamp(&mut precinct, &rect(2., 2., 4., 4.), None));
        assert_eq!(floors(&precinct), [(WOOD, 32., 1)]);
        assert!(stamp(&mut precinct, &rect(2., 2., 4., 4.), Some(WOOD)));
        assert_eq!(floors(&precinct), [(WOOD, 36., 0)]);
    }

    #[test]
    fn a_stamp_that_changes_nothing_is_no_edit() {
        let mut precinct = PrecinctAsset::default();
        assert!(!stamp(&mut precinct, &rect(0., 0., 2., 2.), None));
        assert!(precinct.tiers.is_empty());
        stamp(&mut precinct, &rect(0., 0., 6., 6.), Some(WOOD));
        assert!(!stamp(&mut precinct, &rect(2., 2., 4., 4.), Some(WOOD)));
        assert!(!stamp(&mut precinct, &rect(8., 8., 9., 9.), None));
        // Nor is an outline with no area.
        let line = [Vec2::ZERO, Vec2::X, Vec2::X * 2.];
        assert!(!stamp(&mut precinct, &line, Some(SLATE)));
        assert_eq!(precinct.floor_surfaces, [WOOD]);
    }

    #[test]
    fn other_tiers_are_left_alone() {
        let mut precinct = PrecinctAsset::default();
        stamp(&mut precinct, &rect(0., 0., 2., 2.), Some(WOOD));
        assert!(stamp_floor(
            &mut precinct,
            2,
            &rect(0., 0., 2., 2.),
            Some(SLATE.into())
        ));
        assert_eq!(floors(&precinct), [(WOOD, 4., 0)]);
        assert_eq!(precinct.find_tier(2).unwrap().pfloors.len(), 1);
    }

    /// A drawn outline is wound as it was clicked, may cross itself, and is cut at the precinct's
    /// edge; faery's floors repeat their first point.
    #[test]
    fn any_outline_will_do() {
        let mut precinct = PrecinctAsset::default();
        let mut backwards = rect(-1., 0., 2., 2.);
        backwards.reverse();
        assert!(stamp(&mut precinct, &backwards, Some(WOOD)));
        assert_eq!(floors(&precinct), [(WOOD, 4., 0)]);

        let floor = &mut precinct.tiers[0].pfloors[0];
        floor.poly.push(floor.poly[0]);
        assert!(stamp(&mut precinct, &rect(2., 0., 3., 2.), Some(WOOD)));
        assert_eq!(floors(&precinct), [(WOOD, 6., 0)]);

        // A bow tie: two triangles.
        let bow = [(10., 0.), (12., 2.), (12., 0.), (10., 2.)].map(Vec2::from);
        assert!(stamp(&mut precinct, &bow, Some(SLATE)));
        let slate: f32 = floors(&precinct)
            .iter()
            .filter(|(surface, ..)| *surface == SLATE)
            .map(|(_, area, _)| area)
            .sum();
        assert_eq!(slate, 2.);
    }
}
