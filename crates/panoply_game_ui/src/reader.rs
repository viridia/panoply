//! The reader: what a sign, plaque or book says, on its face or pages, a screen of its own. Escape
//! or a click outside the face closes it.
//!
//! The text is Markdown in the reader's subset ([`crate::writing`]), a phrase or a [`Document`].
//! A sign or plaque centres its lines unless a marker or class aligns them; emphasis is lettered
//! plain, and a scene break not at all. A codex shows two pages facing, a scroll or parchment one,
//! broken by [`crate::paged_text`]; their arrows and the arrow keys turn them, beside a codex's
//! pages and above and below the others'. Each has its sounds, opening, turning and closing.

use bevy::{
    asset::LoadState,
    ecs::template::EntityTemplate,
    input::{keyboard::KeyboardInput, ButtonState},
    input_focus::{Focusable, FocusedInput},
    prelude::*,
    scene::{bsn, on, Scene},
    text::FontSourceTemplate,
    ui_widgets::RequestClose,
    window::PrimaryWindow,
};
use panoply_core::{GameScreen, BOOK_HEADING_FONT, CARVED_FONT, GAME_UI_FONT, HANDWRITING_FONT};
use serde::{Deserialize, Serialize};

use crate::{
    document::Document,
    paged_text::{KeepWithNext, PagedText, TextPage},
    styles::modal,
    writing::{parse_writing, Align, Block, BlockKind},
    CloseDialogExt, DialogStart, ScreenDialog,
};

pub(crate) struct ReaderPlugin;

impl Plugin for ReaderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (open_pending, show_spread));
    }
}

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
    /// A bound book, two pages facing.
    Codex,
    /// A scroll, a page at a time.
    Scroll,
    /// A sheet in a hand, as a note or letter, a page at a time.
    Parchment,
}

/// What the reader shows.
pub enum ReaderText {
    /// A phrase, kept line by line.
    Phrase(String),
    /// A document, or an entry of one; the reader opens once it has loaded.
    Document(Handle<Document>),
}

/// Opens the reader on `text`, lettered in `style`.
pub struct OpenReader {
    pub text: ReaderText,
    pub style: ReaderStyle,
}

impl Command for OpenReader {
    type Out = ();

    fn apply(self, world: &mut World) {
        let blocks = match self.text {
            ReaderText::Phrase(text) => parse_writing(&text),
            ReaderText::Document(document) => {
                match world.resource::<Assets<Document>>().get(&document) {
                    Some(loaded) => loaded.blocks.clone(),
                    None => {
                        world.spawn(PendingReader {
                            document,
                            style: self.style,
                        });
                        return;
                    }
                }
            }
        };
        open_reader(world, blocks, self.style);
    }
}

/// A reader waiting for its document to load.
#[derive(Component)]
struct PendingReader {
    document: Handle<Document>,
    style: ReaderStyle,
}

/// Opens each pending reader once its document has loaded, or drops it if the load failed.
fn open_pending(
    pending: Query<(Entity, &PendingReader)>,
    documents: Res<Assets<Document>>,
    assets: Res<AssetServer>,
    mut commands: Commands,
) {
    for (entity, reader) in &pending {
        if let Some(document) = documents.get(&reader.document) {
            let (blocks, style) = (document.blocks.clone(), reader.style);
            commands.queue(move |world: &mut World| open_reader(world, blocks, style));
            commands.entity(entity).despawn();
        } else if let Some(LoadState::Failed(error)) = assets.get_load_state(&reader.document) {
            error!("read: {error}");
            commands.entity(entity).despawn();
        }
    }
}

fn open_reader(world: &mut World, blocks: Vec<Block>, style: ReaderStyle) {
    let look = match style {
        ReaderStyle::Sign => &SIGN,
        ReaderStyle::Plaque => &PLAQUE,
        ReaderStyle::Codex | ReaderStyle::Scroll | ReaderStyle::Parchment => {
            let paged = paged_look(style);
            play_sound(world, paged.open);
            world.commands().spawn_scene(paged_reader(style, blocks));
            return;
        }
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
        .filter(|block| block.kind != BlockKind::Break)
        .map(|block| carved(look, block, &offsets))
        .collect();
    bsn! {
        @modal()
        #Reader
        ScreenDialog({GameScreen::Reader})
        on(close_requested)
        Children [
            // Focus starts here, having nowhere else, so that Escape reaches the dialog.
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
            DialogStart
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
    let size = if block.kind == BlockKind::Title {
        look.font_size * TITLE_SCALE
    } else {
        look.font_size
    };
    let justify = match block.align {
        None | Some(Align::Center) => Justify::Center,
        Some(Align::Right) => Justify::Right,
    };
    let text = block.text();
    let shades: Vec<_> = offsets
        .iter()
        .map(|&offset| shaded(text.clone(), size, justify, look.color, look.shade, offset))
        .collect();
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
            TextLayout { justify: justify }
            TextColor(color)
            TextShadow { offset: LIGHT_OFFSET, color: light }
            --
            {shades}
        ]
    }
}

/// A copy of a block's text laid over the one in flow, its shadow one of the shades.
fn shaded(
    text: String,
    size: f32,
    justify: Justify,
    color: Color,
    shade: Color,
    offset: Vec2,
) -> impl Scene {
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
        TextLayout { justify: justify }
        TextColor(color)
        TextShadow { offset: offset, color: shade }
    }
}

/// Observes the reader's root, where its `RequestClose` arrives. Pages close with their sound.
fn close_requested(
    close: On<RequestClose>,
    pages: Query<(&ReaderPages, &ChildOf)>,
    mut commands: Commands,
) {
    let root = close.event_target();
    if let Some((pages, _)) = pages.iter().find(|(_, child_of)| child_of.parent() == root) {
        let sound = paged_look(pages.style).close;
        commands.queue(move |world: &mut World| play_sound(world, sound));
    }
    commands.entity(root).close_dialog();
}

/// Plays the sound at `path` once.
fn play_sound(world: &mut World, path: &'static str) {
    let source = world.resource::<AssetServer>().load(path);
    world.spawn((AudioPlayer::new(source), PlaybackSettings::DESPAWN));
}

/// A frame whose text is shown a page or two at a time, after faery's `frameStyles` and its CSS.
struct PagedLook {
    /// The frame's art, drawn at its own size: faery's, at one pixel to the logical pixel.
    frame: &'static str,
    size: Vec2,
    /// From the frame's top left to the first page's: faery's insets, and its 8 pixels of padding.
    /// The pages end as far from the bottom.
    inset: Vec2,
    page_width: f32,
    /// Pages shown at once, side by side, `gutter` apart.
    facing: u32,
    gutter: f32,
    /// Paragraphs' face and size, and titles' and headings' face.
    font: &'static str,
    text_size: f32,
    heading_font: &'static str,
    /// Arrows above and below the page, not beside.
    vertical: bool,
    /// Sounds, from the assets folder.
    open: &'static str,
    turn: &'static str,
    close: &'static str,
}

const CODEX: PagedLook = PagedLook {
    frame: "modals/books/codex.png",
    size: Vec2::new(830., 561.),
    inset: Vec2::new(72., 64.),
    page_width: 303.,
    facing: 2,
    gutter: 80.,
    font: GAME_UI_FONT,
    text_size: 16.,
    heading_font: BOOK_HEADING_FONT,
    vertical: false,
    open: "sfx/book-open.ogg",
    turn: "sfx/book-page-turn.ogg",
    close: "sfx/book-close.ogg",
};

const SCROLL: PagedLook = PagedLook {
    frame: "modals/books/scroll.png",
    size: Vec2::new(400., 512.),
    inset: Vec2::new(72., 72.),
    page_width: 256.,
    facing: 1,
    gutter: 0.,
    font: GAME_UI_FONT,
    text_size: 16.,
    heading_font: BOOK_HEADING_FONT,
    vertical: true,
    open: "sfx/scroll-open.ogg",
    turn: "sfx/scroll-page-turn.ogg",
    close: "sfx/scroll-close.ogg",
};

const PARCHMENT: PagedLook = PagedLook {
    frame: "modals/books/parchment.png",
    size: Vec2::new(400., 512.),
    inset: Vec2::new(72., 64.),
    page_width: 256.,
    facing: 1,
    gutter: 0.,
    font: HANDWRITING_FONT,
    text_size: 20.,
    heading_font: HANDWRITING_FONT,
    vertical: true,
    open: "sfx/scroll-open.ogg",
    turn: "sfx/scroll-page-turn.ogg",
    close: "sfx/scroll-close.ogg",
};

/// A paged style's look; a carved one's is the codex's, which it never asks for.
fn paged_look(style: ReaderStyle) -> &'static PagedLook {
    match style {
        ReaderStyle::Scroll => &SCROLL,
        ReaderStyle::Parchment => &PARCHMENT,
        ReaderStyle::Codex | ReaderStyle::Sign | ReaderStyle::Plaque => &CODEX,
    }
}

/// The ink, faery's, for every paged look.
const INK: Color = Color::srgb_u8(0x58, 0x4b, 0x36);
/// A heading's size against a paragraph's, as faery's.
const HEADING_SCALE: f32 = 1.2;
/// A quotation's indent from the page's left.
const QUOTATION_INDENT: f32 = 24.;
/// The arrows: faery's colour, and its places, a strip along each side of the frame.
const ARROW_COLOR: Color = Color::srgb_u8(0x7c, 0x6a, 0x4d);
const ARROW_SIZE: f32 = 40.;
const ARROW_EDGE: f32 = 16.;
const ARROW_BREADTH: f32 = 32.;
/// What stands for a scene break, centred.
const SCENE_BREAK: &str = "*\u{2003}*\u{2003}*";

/// A paged reader's frame, open at spread `spread`, counting from 0, of its [`PagedText`] `text`.
#[derive(Component, Debug, Reflect, FromTemplate)]
#[reflect(Component)]
pub struct ReaderPages {
    pub style: ReaderStyle,
    pub spread: u32,
    pub text: Entity,
}

/// A page of a spread, counting from the left.
#[derive(Component, Debug, Clone, Copy, Default)]
struct SpreadSide(u32);

/// An arrow of a paged reader, which turns it by `self.0` spreads.
#[derive(Component, Debug, Clone, Copy, Default)]
struct PageArrow(i32);

fn paged_reader(style: ReaderStyle, blocks: Vec<Block>) -> impl Scene {
    let look = paged_look(style);
    let blocks: Vec<_> = blocks
        .into_iter()
        .map(|block| page_block(look, block))
        .collect();
    bsn! {
        @modal()
        #Reader
        ScreenDialog({GameScreen::Reader})
        on(close_requested)
        Children [
            // Focus starts here, so that Escape and the arrow keys reach the dialog.
            #ReaderPages
            Node { width: px(look.size.x), height: px(look.size.y) }
            ImageNode { image: {look.frame} }
            ReaderPages { style: style, spread: 0, text: #ReaderText }
            Focusable
            DialogStart
            on(turn_by_key)
            Children [
                // Shaped here, unseen, and shown by the pages.
                #ReaderText
                Node {
                    position_type: PositionType::Absolute,
                    left: px(look.inset.x),
                    top: px(look.inset.y),
                    width: px(look.page_width),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                }
                PagedText::new(PARAGRAPH_GAP)
                Visibility::Hidden
                Children [ {blocks} ]
                --
                @page(look, 0, #ReaderText)
                --
                @page(look, 1, #ReaderText)
                --
                @page_arrow(look, -1)
                --
                @page_arrow(look, 1)
            ]
        ]
    }
}

/// Page `side` of a spread, from the left, of the [`PagedText`] `text`; not shown past the look's
/// facing pages.
fn page(look: &PagedLook, side: u32, text: EntityTemplate) -> impl Scene {
    let left = look.inset.x + side as f32 * (look.page_width + look.gutter);
    let height = look.size.y - 2. * look.inset.y;
    let display = if side < look.facing {
        Display::Flex
    } else {
        Display::None
    };
    bsn! {
        Node {
            display: display,
            position_type: PositionType::Absolute,
            left: px(left),
            top: px(look.inset.y),
            width: px(look.page_width),
            height: px(height),
        }
        TextPage { source: text, page: side }
        SpreadSide(side)
        Pickable::IGNORE
    }
}

/// The arrow turning back (`by` -1, left or above) or on (1, right or below): a guillemet, turned
/// to point up or down on a vertical look.
fn page_arrow(look: &PagedLook, by: i32) -> impl Scene {
    let back = by < 0;
    let glyph = if back { "\u{2039}" } else { "\u{203a}" };
    let name = if back { "PagePrevious" } else { "PageNext" };
    let (near, far, edge, breadth) = (px(ARROW_EDGE), Val::Auto, px(ARROW_EDGE), px(ARROW_BREADTH));
    let (start, end) = if back { (near, far) } else { (far, near) };
    // A strip along the frame's edge where it turns: its sides at the ends, its top and bottom
    // across, or the other way round.
    let (left, right, top, bottom, width, height, rotation) = if look.vertical {
        (
            edge,
            edge,
            start,
            end,
            Val::Auto,
            breadth,
            Rot2::degrees(90.),
        )
    } else {
        (start, end, edge, edge, breadth, Val::Auto, Rot2::IDENTITY)
    };
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: left,
            right: right,
            top: top,
            bottom: bottom,
            width: width,
            height: height,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Name::new(name)
        PageArrow(by)
        Visibility::Hidden
        on(turn_by_arrow)
        Children [
            Text(glyph)
            TextFont {
                font: {FontSourceTemplate::Family(GAME_UI_FONT.into())},
                font_size: FontSize::Px(ARROW_SIZE),
            }
            TextColor(ARROW_COLOR)
            UiTransform { rotation: rotation }
            Pickable::IGNORE
        ]
    }
}

/// A block on a page: titles and headings in the look's heading face, kept with what follows;
/// the rest in its text face, emphasis in italic.
fn page_block(look: &PagedLook, block: Block) -> impl Scene {
    let (font, scale, keep) = match block.kind {
        BlockKind::Title => (look.heading_font, TITLE_SCALE, true),
        BlockKind::Heading => (look.heading_font, HEADING_SCALE, true),
        BlockKind::Subtitle => (look.font, 1., true),
        BlockKind::Paragraph | BlockKind::Break => (look.font, 1., false),
    };
    let size = look.text_size * scale;
    let justify = match (block.align, block.kind) {
        (Some(Align::Center), _)
        | (None, BlockKind::Title | BlockKind::Subtitle | BlockKind::Break) => Justify::Center,
        (Some(Align::Right), _) => Justify::Right,
        (None, _) => Justify::Left,
    };
    let indent = if block.quotation {
        QUOTATION_INDENT
    } else {
        0.
    };
    let spans: Vec<_> = if block.kind == BlockKind::Break {
        vec![page_span(SCENE_BREAK.into(), font, size, false)]
    } else {
        block
            .spans
            .into_iter()
            .map(|span| page_span(span.text, font, size, span.emphasis))
            .collect()
    };
    bsn! {
        Node { margin: UiRect::left(px(indent)) }
        Text("")
        TextFont {
            font: {FontSourceTemplate::Family(font.into())},
            font_size: FontSize::Px(size),
        }
        TextLayout { justify: justify }
        TextColor(INK)
        KeepWithNext(keep)
        Children [ {spans} ]
    }
}

/// A run of a block's text, in italic if emphasized.
fn page_span(text: String, font: &'static str, size: f32, emphasis: bool) -> impl Scene {
    let style = if emphasis {
        FontStyle::Italic
    } else {
        FontStyle::Normal
    };
    bsn! {
        TextSpan(text)
        TextFont {
            font: {FontSourceTemplate::Family(font.into())},
            font_size: FontSize::Px(size),
            style: style,
        }
        TextColor(INK)
    }
}

/// The spreads `pages` fill, `facing` pages to a spread, at least one.
fn spreads(pages: u32, facing: u32) -> u32 {
    pages.div_ceil(facing).max(1)
}

/// The last spread of `pages`' text, 0 until it has laid out.
fn last_spread(pages: &ReaderPages, texts: &Query<&PagedText>) -> u32 {
    let facing = paged_look(pages.style).facing;
    texts
        .get(pages.text)
        .map_or(0, |text| spreads(text.pages, facing) - 1)
}

/// Turns `pages` by `by` spreads, within its text, with its sound.
fn turn(pages: &mut ReaderPages, texts: &Query<&PagedText>, by: i32, commands: &mut Commands) {
    let spread = pages
        .spread
        .saturating_add_signed(by)
        .min(last_spread(pages, texts));
    if pages.spread != spread {
        pages.spread = spread;
        let sound = paged_look(pages.style).turn;
        commands.queue(move |world: &mut World| play_sound(world, sound));
    }
}

/// The arrow keys, bubbled up from a paged reader's frame, turn it: left and up back, right and
/// down on.
fn turn_by_key(
    mut input: On<FocusedInput<KeyboardInput>>,
    mut readers: Query<&mut ReaderPages>,
    texts: Query<&PagedText>,
    mut commands: Commands,
) {
    let key = &input.event().input;
    if key.state != ButtonState::Pressed {
        return;
    }
    let by = match key.key_code {
        KeyCode::ArrowLeft | KeyCode::ArrowUp => -1,
        KeyCode::ArrowRight | KeyCode::ArrowDown => 1,
        _ => return,
    };
    let Ok(mut pages) = readers.get_mut(input.event_target()) else {
        return;
    };
    input.propagate(false);
    turn(&mut pages, &texts, by, &mut commands);
}

/// A click on an arrow turns its reader.
fn turn_by_arrow(
    mut click: On<PointerClick>,
    arrows: Query<(&PageArrow, &ChildOf)>,
    mut readers: Query<&mut ReaderPages>,
    texts: Query<&PagedText>,
    mut commands: Commands,
) {
    let Ok((arrow, child_of)) = arrows.get(click.event_target()) else {
        return;
    };
    click.propagate(false);
    if let Ok(mut pages) = readers.get_mut(child_of.parent()) {
        turn(&mut pages, &texts, arrow.0, &mut commands);
    }
}

/// Shows each paged reader's spread: its pages' numbers, and an arrow each way there is a spread
/// to turn to.
fn show_spread(
    readers: Query<&ReaderPages>,
    texts: Query<&PagedText>,
    mut pages: Query<(&mut TextPage, &SpreadSide, &ChildOf)>,
    mut arrows: Query<(&PageArrow, &mut Visibility, &ChildOf)>,
) {
    for (mut page, side, child_of) in &mut pages {
        let Ok(reader) = readers.get(child_of.parent()) else {
            continue;
        };
        let number = reader.spread * paged_look(reader.style).facing + side.0;
        if page.page != number {
            page.page = number;
        }
    }
    for (arrow, mut visibility, child_of) in &mut arrows {
        let Ok(reader) = readers.get(child_of.parent()) else {
            continue;
        };
        let open = if arrow.0 < 0 {
            reader.spread > 0
        } else {
            reader.spread < last_spread(reader, &texts)
        };
        let shown = if open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shades_step_a_physical_pixel_to_the_same_depth() {
        let ys = |scale| -> Vec<f32> { shade_offsets(scale).iter().map(|o| o.y).collect() };
        assert_eq!(ys(1.), [0., -1., -2.]);
        assert_eq!(ys(2.), [0., -0.5, -1., -1.5, -2.]);
        assert!(shade_offsets(2.).iter().all(|o| o.x == -SHADE_LEFT));
    }

    #[test]
    fn a_spread_holds_its_facing_pages() {
        assert_eq!(
            [0, 1, 2, 3, 5].map(|pages| spreads(pages, 2)),
            [1, 1, 1, 2, 3]
        );
        assert_eq!([0, 1, 3].map(|pages| spreads(pages, 1)), [1, 1, 3]);
    }
}
