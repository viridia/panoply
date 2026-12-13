//! Text shaped once and shown a page at a time: a [`PagedText`] column of text blocks, each laid
//! out by Bevy as any text is, and [`TextPage`] nodes, each showing one page of it. A page breaks
//! between lines, so a paragraph runs on from one page to the next.
//!
//! A page shows its lines as fragments: nodes holding a [`TextLayoutInfo`] copied from a block's,
//! only the glyphs of the fragment's lines, and no [`Text`], so Bevy's text systems leave them
//! alone while its renderer draws them. The glyphs are in the font atlas already, put there by the
//! block's own layout. A fragment's glyphs all take its block's [`TextColor`]; underlines,
//! strikethroughs and shadows are not carried.

use std::ops::Range;

use bevy::{
    prelude::*,
    text::{ComputedTextBlock, TextLayoutInfo},
    ui::UiGlobalTransform,
};

pub(crate) struct PagedTextPlugin;

impl Plugin for PagedTextPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (note_layouts, show_pages).chain());
    }
}

/// A column of text blocks, its children, to be shown a page at a time by [`TextPage`]s. Hide it:
/// its blocks are shaped where it is, and shown where the pages are. Its width is the pages'.
#[derive(Component, Debug, Default, Clone, Reflect)]
#[reflect(Component, Default, Clone)]
pub struct PagedText {
    /// Between blocks, in logical pixels; none at the top of a page.
    pub gap: f32,
    /// How many pages it fills, at the size of its pages; 0 until its blocks have laid out.
    pub pages: u32,
    /// Counts its blocks' layouts, so a page shows the latest.
    #[reflect(ignore)]
    layouts: u32,
}

impl PagedText {
    pub fn new(gap: f32) -> Self {
        Self { gap, ..default() }
    }
}

/// On a block of a [`PagedText`]: if true, it does not end a page while there is a line after it,
/// as a heading stays with its text.
#[derive(Component, Debug, Default, Clone, Reflect)]
#[reflect(Component, Default, Clone)]
pub struct KeepWithNext(pub bool);

/// A node showing page `page` of the [`PagedText`] `source`, counted from 0. Its pages are all the
/// size of its content box, so it shows the page it would be among pages like it. Its children
/// are its lines.
#[derive(Component, Debug, Clone, Reflect, FromTemplate)]
#[reflect(Component)]
#[require(Node, ShownPage)]
pub struct TextPage {
    pub source: Entity,
    pub page: u32,
}

/// What a page shows: its number, its height, and its source's layout count.
#[derive(Component, Debug, Default, PartialEq)]
struct ShownPage(Option<(u32, u32, u32)>);

/// Counts each laid-out block against its [`PagedText`].
fn note_layouts(
    changed: Query<&ChildOf, Changed<TextLayoutInfo>>,
    mut sources: Query<&mut PagedText>,
) {
    for child_of in &changed {
        if let Ok(mut source) = sources.get_mut(child_of.parent()) {
            source.layouts = source.layouts.wrapping_add(1);
        }
    }
}

/// A block's lines, as its layout and the column place them.
#[derive(Debug, Clone, PartialEq)]
struct BlockLines {
    /// Each line's top and bottom, from the block's top.
    lines: Vec<(f32, f32)>,
    keep_with_next: bool,
}

/// A run of a block's lines on a page.
#[derive(Debug, Clone, PartialEq)]
struct Fragment {
    block: usize,
    lines: Range<usize>,
    /// From the page's top.
    top: f32,
}

/// Fills pages of `height` with `blocks`' lines in order, `gap` between blocks and none at a
/// page's top. A block that keeps with the next starts a page rather than end one: with the blocks
/// after it that keep, and the first line of the one that does not. A line taller than a page
/// fills one alone. There is always a page.
fn paginate(blocks: &[BlockLines], gap: f32, height: f32) -> Vec<Vec<Fragment>> {
    let mut pages = vec![Vec::new()];
    // Where the next line goes on the page; none yet when the page is empty.
    let mut y: Option<f32> = None;
    for (index, block) in blocks.iter().enumerate() {
        if block.lines.is_empty() {
            continue;
        }
        if block.keep_with_next && y.is_some() {
            let kept = kept_height(&blocks[index..], gap);
            if y.unwrap() + gap + kept > height {
                pages.push(Vec::new());
                y = None;
            }
        }
        let mut start = y.map_or(0., |y| y + gap);
        let mut first = 0;
        for line in 0..block.lines.len() {
            let bottom = start + block.lines[line].1 - block.lines[first].0;
            let on_page = line > first || y.is_some();
            if bottom > height && on_page {
                if line > first {
                    let page = pages.last_mut().unwrap();
                    page.push(Fragment {
                        block: index,
                        lines: first..line,
                        top: start,
                    });
                }
                pages.push(Vec::new());
                start = 0.;
                first = line;
                y = None;
            }
        }
        let last = block.lines.len() - 1;
        pages.last_mut().unwrap().push(Fragment {
            block: index,
            lines: first..block.lines.len(),
            top: start,
        });
        y = Some(start + block.lines[last].1 - block.lines[first].0);
    }
    pages
}

/// The height of the blocks that keep with the next, from the first of `blocks`, and of the first
/// line of the block after them.
fn kept_height(blocks: &[BlockLines], gap: f32) -> f32 {
    let mut height = 0.;
    for (index, block) in blocks.iter().filter(|b| !b.lines.is_empty()).enumerate() {
        if index > 0 {
            height += gap;
        }
        let top = block.lines[0].0;
        if !block.keep_with_next {
            return height + block.lines[0].1 - top;
        }
        height += block.lines.last().unwrap().1 - top;
    }
    height
}

/// A block's lines from its layout: each run's line box, in physical pixels, in order.
fn block_lines(layout: &TextLayoutInfo) -> Vec<(f32, f32)> {
    let mut lines: Vec<(f32, f32)> = Vec::new();
    for run in &layout.run_geometry {
        let line = (run.bounds.min.y, run.bounds.max.y);
        if lines.last() != Some(&line) {
            lines.push(line);
        }
    }
    lines
}

/// The top left of a node's content box, in physical pixels in its UI target.
fn content_origin(node: &ComputedNode, transform: &UiGlobalTransform) -> Vec2 {
    transform.translation + node.content_box().min
}

/// Shows each page whose page, size or source's layouts have changed: its lines as fragments.
fn show_pages(
    mut pages: Query<(Entity, &TextPage, &ComputedNode, &mut ShownPage)>,
    mut sources: Query<(&mut PagedText, &Children)>,
    blocks: Query<(
        &TextLayoutInfo,
        &ComputedNode,
        &UiGlobalTransform,
        &TextColor,
        Option<&KeepWithNext>,
    )>,
    mut commands: Commands,
) {
    for (entity, page, node, mut shown) in &mut pages {
        let Ok((mut source, children)) = sources.get_mut(page.source) else {
            continue;
        };
        let height = node.content_box().height();
        let now = Some((page.page, height.to_bits(), source.layouts));
        if shown.0 == now || height <= 0. {
            continue;
        }
        shown.0 = now;
        let scale = node.inverse_scale_factor;
        let column: Vec<_> = children.iter().filter_map(|b| blocks.get(b).ok()).collect();
        let lines: Vec<_> = column
            .iter()
            .map(|(layout, .., keep)| BlockLines {
                lines: block_lines(layout),
                keep_with_next: keep.is_some_and(|keep| keep.0),
            })
            .collect();
        let laid_out = paginate(&lines, source.gap / scale, height);
        let count = u32::try_from(laid_out.len()).unwrap_or(u32::MAX);
        if source.pages != count {
            source.pages = count;
        }
        let origin = column
            .first()
            .map(|(_, node, transform, ..)| content_origin(node, transform));
        let mut page_commands = commands.entity(entity);
        page_commands.despawn_related::<Children>();
        let (Some(origin), Some(fragments)) = (origin, laid_out.get(page.page as usize)) else {
            continue;
        };
        for fragment in fragments {
            let (layout, block_node, transform, color, _) = column[fragment.block];
            let block = &lines[fragment.block].lines;
            let top = block[fragment.lines.start].0;
            let bottom = block[fragment.lines.end - 1].1;
            let glyphs = layout
                .glyphs
                .iter()
                .filter(|glyph| (top..bottom).contains(&glyph.position.y))
                .map(|glyph| {
                    let mut glyph = glyph.clone();
                    glyph.position.y -= top;
                    glyph
                })
                .collect();
            let left = content_origin(block_node, transform).x - origin.x;
            let size = Vec2::new(block_node.content_box().width(), bottom - top);
            page_commands.with_child((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(left * scale),
                    top: px(fragment.top * scale),
                    width: px(size.x * scale),
                    height: px(size.y * scale),
                    ..default()
                },
                TextLayoutInfo {
                    scale_factor: layout.scale_factor,
                    glyphs,
                    size,
                    ..default()
                },
                ComputedTextBlock::default(),
                *color,
                Pickable::IGNORE,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block of `count` lines of `line` height.
    fn block(count: usize, line: f32) -> BlockLines {
        BlockLines {
            lines: (0..count)
                .map(|i| (i as f32 * line, (i + 1) as f32 * line))
                .collect(),
            keep_with_next: false,
        }
    }

    fn heading(line: f32) -> BlockLines {
        BlockLines {
            keep_with_next: true,
            ..block(1, line)
        }
    }

    fn fragment(block: usize, lines: Range<usize>, top: f32) -> Fragment {
        Fragment { block, lines, top }
    }

    #[test]
    fn a_paragraph_runs_on_to_the_next_page_between_lines() {
        let pages = paginate(&[block(3, 10.), block(4, 10.)], 5., 50.);
        assert_eq!(
            pages,
            [
                vec![fragment(0, 0..3, 0.), fragment(1, 0..1, 35.)],
                vec![fragment(1, 1..4, 0.)],
            ]
        );
    }

    #[test]
    fn a_heading_that_would_end_a_page_starts_the_next() {
        let pages = paginate(&[block(4, 10.), heading(15.), block(2, 10.)], 5., 50.);
        assert_eq!(
            pages,
            [
                vec![fragment(0, 0..4, 0.)],
                vec![fragment(1, 0..1, 0.), fragment(2, 0..2, 20.)],
            ]
        );
    }

    #[test]
    fn a_heading_with_room_for_a_line_after_it_stays() {
        let pages = paginate(&[block(2, 10.), heading(10.), block(3, 10.)], 5., 50.);
        assert_eq!(
            pages,
            [
                vec![
                    fragment(0, 0..2, 0.),
                    fragment(1, 0..1, 25.),
                    fragment(2, 0..1, 40.)
                ],
                vec![fragment(2, 1..3, 0.)],
            ]
        );
    }

    #[test]
    fn a_line_taller_than_a_page_fills_one_alone() {
        let pages = paginate(&[block(1, 10.), block(1, 80.), block(1, 10.)], 5., 50.);
        assert_eq!(
            pages,
            [
                vec![fragment(0, 0..1, 0.)],
                vec![fragment(1, 0..1, 0.)],
                vec![fragment(2, 0..1, 0.)],
            ]
        );
    }

    #[test]
    fn nothing_is_one_empty_page() {
        assert_eq!(paginate(&[], 5., 50.), [vec![]]);
    }
}
