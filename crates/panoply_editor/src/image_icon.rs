//! An icon drawn from an image. Feathers' `icon` draws only SVG documents, and the editor's icons
//! are PNGs.

use bevy::{feathers::display::ThemedIcon, prelude::*};

/// The icon at the asset path `image`, 14 px high unless a `Node` after it says otherwise, as wide
/// as its shape makes it, and tinted by the text color.
pub(crate) fn image_icon(image: &'static str) -> impl Scene {
    bsn! {
        Node { height: px(14) }
        ImageNode { image: image }
        ThemedIcon
    }
}
