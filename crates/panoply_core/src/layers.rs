use bevy::{camera::visibility::RenderLayers, prelude::*};

/// The layer of portal apertures, the surfaces that show a portal camera's image. The primary
/// camera renders it, beside its realm's layer; portal cameras do not, since an aperture drawn in
/// its own camera's view would read the image that camera is writing. Above the realms' layers,
/// which [`ReservedLayers`] hands out from 1.
pub const PORTAL_APERTURE_LAYER: usize = 31;

/// The layer the primary camera renders in place of its realm's in the planning view
/// ([`Viewpoint::is_planning`](crate::Viewpoint::is_planning)): the far layer and the editor's
/// blocks, all in the viewed realm. What is drawn in detail is on the realm's layer alone.
pub const PLANNING_LAYER: usize = 30;

#[derive(Default, Resource)]
pub struct ReservedLayers(RenderLayers);

impl ReservedLayers {
    pub fn next_unused(&mut self) -> usize {
        let mut layer: usize = 1;
        while [PLANNING_LAYER, PORTAL_APERTURE_LAYER].contains(&layer)
            || self.0.intersects(&RenderLayers::layer(layer))
        {
            layer += 1;
        }
        self.0 = self.0.clone().with(layer);
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_layer_with_a_use_of_its_own_is_given() {
        let mut layers = ReservedLayers::default();
        let given: Vec<_> = (0..40).map(|_| layers.next_unused()).collect();
        assert!(!given.contains(&PLANNING_LAYER));
        assert!(!given.contains(&PORTAL_APERTURE_LAYER));
        assert!(given.windows(2).all(|two| two[0] < two[1]));
    }
}
