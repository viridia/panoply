//! The reader: what a sign or plaque says, lettered on its face, a screen of its own. Escape or a
//! click outside the face closes it.
//!
//! The text is Markdown in the subset a sign uses: `#` its title, a `#` line each if it has
//! several, then paragraphs, a line break within one kept, since a sign is lettered line by line. What the subset leaves out, emphasis
//! among it, is read as plain text.

use bevy::{
    input_focus::Focusable,
    prelude::*,
    scene::{bsn, on, Scene},
    text::FontSourceTemplate,
    ui_widgets::RequestClose,
    window::PrimaryWindow,
};
use panoply_core::{GameScreen, CARVED_FONT};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};

use crate::{
    styles::{modal, BARRIER_COLOR},
    CloseDialogExt, ScreenDialog,
};

/// How a writing is shown: the face it is lettered on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Reflect, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReaderStyle {
    /// Painted wood.
    #[default]
    Sign,
    /// Carved stone.
    Plaque,
}

/// A paragraph or the title, as the reader letters it.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub title: bool,
    /// Its lines, joined by `\n`.
    pub text: String,
}

/// Reads a writing's text into its title and paragraphs. Quotes are curled, `--` becomes an en
/// dash and `...` an ellipsis.
pub fn parse_writing(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut current: Option<Block> = None;
    for event in Parser::new_ext(text, Options::ENABLE_SMART_PUNCTUATION) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                current = Some(Block {
                    title: level == pulldown_cmark::HeadingLevel::H1,
                    text: String::new(),
                });
            }
            Event::Start(Tag::Paragraph) => {
                current = Some(Block {
                    title: false,
                    text: String::new(),
                });
            }
            Event::End(TagEnd::Heading(_) | TagEnd::Paragraph) => {
                let Some(block) = current.take().filter(|block| !block.text.is_empty()) else {
                    continue;
                };
                // A heading is one line, so a title of several is several headings in a row,
                // which are one title.
                match blocks.last_mut() {
                    Some(last) if last.title && block.title => {
                        last.text.push('\n');
                        last.text.push_str(&block.text);
                    }
                    _ => blocks.push(block),
                }
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some(block) = &mut current {
                    block.text.push_str(&text);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(block) = &mut current {
                    block.text.push('\n');
                }
            }
            _ => {}
        }
    }
    blocks
}

/// Opens the reader on `text`, lettered in `style`.
pub struct OpenReader {
    pub text: String,
    pub style: ReaderStyle,
}

impl Command for OpenReader {
    type Out = ();

    fn apply(self, world: &mut World) {
        let blocks = parse_writing(&self.text);
        let look = match self.style {
            ReaderStyle::Sign => &SIGN,
            ReaderStyle::Plaque => &PLAQUE,
        };
        // Physical pixels to the logical pixel, as text is laid out.
        let window = world
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .iter(world)
            .next()
            .map_or(1., Window::scale_factor);
        let scale = window * world.get_resource::<UiScale>().map_or(1., |ui| ui.0);
        world.commands().spawn_scene(reader(look, blocks, scale));
    }
}

/// A face and how its letters are cut, after faery's `signCss` and `plaqueCss`.
struct CarvedLook {
    /// The face's art, drawn at its own size: faery's, at one pixel to the logical pixel.
    frame: &'static str,
    size: Vec2,
    /// From the face's edges to its text: faery's insets, and its 8 pixels of padding.
    inset: UiRect,
    /// A paragraph's size; the title's is half again as large.
    font_size: f32,
    color: Color,
    /// The cut's shadowed upper edge, offset up and left.
    shade: Color,
    /// Its lit lower edge, offset down.
    light: Color,
}

const SIGN: CarvedLook = CarvedLook {
    frame: "modals/books/sign.png",
    size: Vec2::new(493., 330.),
    inset: UiRect {
        left: Val::Px(56.),
        right: Val::Px(56.),
        top: Val::Px(40.),
        bottom: Val::Px(40.),
    },
    font_size: 24.,
    color: Color::srgb_u8(0x7c, 0x6a, 0x4d),
    shade: Color::srgb_u8(0x22, 0x22, 0x22),
    light: Color::srgb_u8(0xcd, 0xc6, 0xaf),
};

const PLAQUE: CarvedLook = CarvedLook {
    frame: "modals/books/plaque.png",
    size: Vec2::new(451., 316.),
    inset: UiRect {
        left: Val::Px(56.),
        right: Val::Px(56.),
        top: Val::Px(48.),
        bottom: Val::Px(40.),
    },
    font_size: 20.,
    color: Color::srgb_u8(0x57, 0x5c, 0x5f),
    shade: Color::srgb_u8(0x22, 0x22, 0x22),
    light: Color::srgb_u8(0xdd, 0xdd, 0xdd),
};

/// Heavier than Cinzel's regular, nearer faery's letters, its serifs thicker under the shade.
const CARVED_WEIGHT: FontWeight = FontWeight(600);
/// The title's size against a paragraph's, as faery's.
const TITLE_SCALE: f32 = 1.5;
/// Between paragraphs: faery's 0.7rem.
const PARAGRAPH_GAP: f32 = 11.;
/// The cut's shade, faery's: one pixel left, and from level with the letter to `SHADE_DEPTH` above
/// it. A text has one shadow, so the shade is a stack of copies of the text, one physical pixel
/// apart: further apart, a serif thinner than the step shows each copy as a stripe.
const SHADE_LEFT: f32 = 1.;
const SHADE_DEPTH: f32 = 2.;
/// The cut's lit lower edge, one copy.
const LIGHT_OFFSET: Vec2 = Vec2::new(0., 1.);

/// The shade copies' offsets, in logical pixels, one physical pixel apart at `scale` physical
/// pixels to the logical pixel.
fn shade_offsets(scale: f32) -> Vec<Vec2> {
    let steps = (SHADE_DEPTH * scale).round().max(1.) as usize;
    (0..=steps)
        .map(|step| Vec2::new(-SHADE_LEFT, -SHADE_DEPTH * step as f32 / steps as f32))
        .collect()
}

fn reader(look: &'static CarvedLook, blocks: Vec<Block>, scale: f32) -> impl Scene {
    let frame = look.frame;
    let offsets = shade_offsets(scale);
    let lines: Vec<_> = blocks
        .into_iter()
        .map(|block| carved(look, block, &offsets))
        .collect();
    bsn! {
        @modal(BARRIER_COLOR)
        #Reader
        ScreenDialog({GameScreen::Reader})
        on(close_requested)
        Children [
            // Focusable, having nothing else to focus, so that Escape reaches the dialog.
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                width: px(look.size.x),
                height: px(look.size.y),
                padding: {look.inset},
                overflow: Overflow::clip(),
            }
            ImageNode { image: frame }
            Focusable
            Children [
                // Centred on the face by its auto margins, which, unlike centring by the frame,
                // fall to zero when the text is taller than the face, so the title stays in view
                // and only the end is cut.
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    margin: {UiRect::vertical(Val::Auto)},
                    row_gap: px(PARAGRAPH_GAP),
                }
                Children [ {lines} ]
            ]
        ]
    }
}

/// A block, cut into the face: a copy behind lit below, then copies over it shaded above.
fn carved(look: &CarvedLook, block: Block, offsets: &[Vec2]) -> impl Scene {
    let size = if block.title {
        look.font_size * TITLE_SCALE
    } else {
        look.font_size
    };
    let shades: Vec<_> = offsets
        .iter()
        .map(|&offset| shaded(block.text.clone(), size, look.color, look.shade, offset))
        .collect();
    let text = block.text;
    let (color, light) = (look.color, look.light);
    // A column, so the copy in flow is as wide as the face and centres its lines on it; the others,
    // laid over it, match its width.
    bsn! {
        Node { flex_direction: FlexDirection::Column }
        Children [
            Text(text)
            TextFont {
                font: {FontSourceTemplate::Family(CARVED_FONT.into())},
                font_size: FontSize::Px(size),
                weight: CARVED_WEIGHT,
            }
            TextLayout { justify: Justify::Center }
            TextColor(color)
            TextShadow { offset: LIGHT_OFFSET, color: light }
            --
            {shades}
        ]
    }
}

/// A copy of a block's text laid over the one in flow, its shadow one of the shades.
fn shaded(text: String, size: f32, color: Color, shade: Color, offset: Vec2) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
        }
        Text(text)
        TextFont {
            font: {FontSourceTemplate::Family(CARVED_FONT.into())},
            font_size: FontSize::Px(size),
            weight: CARVED_WEIGHT,
        }
        TextLayout { justify: Justify::Center }
        TextColor(color)
        TextShadow { offset: offset, color: shade }
    }
}

/// Observes the reader's root, where its `RequestClose` arrives.
fn close_requested(close: On<RequestClose>, mut commands: Commands) {
    commands.entity(close.event_target()).close_dialog();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(title: bool, text: &str) -> Block {
        Block {
            title,
            text: text.into(),
        }
    }

    #[test]
    fn shades_step_a_physical_pixel_to_the_same_depth() {
        let ys = |scale| -> Vec<f32> { shade_offsets(scale).iter().map(|o| o.y).collect() };
        assert_eq!(ys(1.), [0., -1., -2.]);
        assert_eq!(ys(2.), [0., -0.5, -1., -1.5, -2.]);
        assert!(shade_offsets(2.).iter().all(|o| o.x == -SHADE_LEFT));
    }

    #[test]
    fn a_plain_phrase_is_one_paragraph() {
        assert_eq!(parse_writing("The Crown"), [block(false, "The Crown")]);
    }

    #[test]
    fn a_title_over_lines_keeps_their_breaks() {
        assert_eq!(
            parse_writing("# All Washed Up\nLaundry and\nDye Services"),
            [
                block(true, "All Washed Up"),
                block(false, "Laundry and\nDye Services"),
            ]
        );
    }

    #[test]
    fn titles_in_a_row_are_one_title_of_several_lines() {
        assert_eq!(
            parse_writing("# The\n# Jolly\n# Jester\n# Inn\n\nRooms"),
            [
                block(true, "The\nJolly\nJester\nInn"),
                block(false, "Rooms"),
            ]
        );
    }

    #[test]
    fn emphasis_is_plain_and_quotes_curl() {
        assert_eq!(
            parse_writing("Marheim's *finest* ale -- \"cheap\"..."),
            [block(
                false,
                "Marheim\u{2019}s finest ale \u{2013} \u{201c}cheap\u{201d}\u{2026}"
            )]
        );
    }

    #[test]
    fn blank_lines_separate_paragraphs() {
        assert_eq!(
            parse_writing("# Heron Creek Armory\n\nEstablished\n\nIn the 12th year."),
            [
                block(true, "Heron Creek Armory"),
                block(false, "Established"),
                block(false, "In the 12th year."),
            ]
        );
    }
}
