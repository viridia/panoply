//! What is read, as Markdown (D158): a sign's phrase or a document's entries. The subset: `#` the
//! title, a `#` line each if it has several; `##` and below a heading; paragraphs; `*` emphasis;
//! `---` a scene break. YAML frontmatter gives a `title` and `subtitle`. A heading's label
//! (`{#Geography}`) starts an entry, and its class `{.center}` centres it. A blockquote opening with
//! `[!CENTER]` or `[!RIGHT]` aligns its paragraphs; one without a marker is a quotation.
//!
//! A sign keeps its line breaks, since it is lettered line by line; a document joins them.

use pulldown_cmark::{Event, HeadingLevel, MetadataBlockKind, Options, Parser, Tag, TagEnd};

/// A paragraph, heading or title, as the reader letters it.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    /// Set by a marker or a class; otherwise the style's own alignment.
    pub align: Option<Align>,
    /// In a blockquote without a marker.
    pub quotation: bool,
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// `#`, or the frontmatter's `title`. Titles in a row are one, of several lines.
    Title,
    /// The frontmatter's `subtitle`.
    Subtitle,
    /// `##` and below.
    Heading,
    Paragraph,
    /// `---`, a scene break, with no text.
    Break,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Center,
    Right,
}

/// A run of text, emphasized or not. A line break within it is `\n`.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub emphasis: bool,
}

impl Block {
    fn new(kind: BlockKind) -> Self {
        Self {
            kind,
            align: None,
            quotation: false,
            spans: Vec::new(),
        }
    }

    /// Its text, emphasis dropped.
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    fn push(&mut self, text: &str, emphasis: bool) {
        match self.spans.last_mut() {
            Some(last) if last.emphasis == emphasis => last.text.push_str(text),
            _ => self.spans.push(Span {
                text: text.into(),
                emphasis,
            }),
        }
    }
}

/// How a soft line break, within a paragraph, is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineBreaks {
    /// As a break: a sign's.
    Kept,
    /// As a space: a document's.
    Joined,
}

/// A text read into blocks.
#[derive(Debug, Default)]
pub(crate) struct Parsed {
    /// The frontmatter's title and subtitle, which head every entry.
    pub header: Vec<Block>,
    pub blocks: Vec<Block>,
    /// Each entry's label and the index of its first block.
    pub labels: Vec<(String, usize)>,
    pub problems: Vec<Problem>,
}

/// Something in the text the subset does not read, at a byte offset.
#[derive(Debug)]
pub(crate) struct Problem {
    pub offset: usize,
    pub message: String,
}

impl Parsed {
    /// Each labeled entry, its blocks headed by the frontmatter's.
    pub fn entries(&self) -> impl Iterator<Item = (&str, Vec<Block>)> {
        self.labels.iter().enumerate().map(|(i, (label, start))| {
            let end = self
                .labels
                .get(i + 1)
                .map_or(self.blocks.len(), |next| next.1);
            let blocks = self.header.iter().chain(&self.blocks[*start..end]);
            (label.as_str(), blocks.cloned().collect())
        })
    }

    fn problem(&mut self, offset: usize, message: String) {
        self.problems.push(Problem { offset, message });
    }

    /// The whole text, its frontmatter's blocks first.
    pub fn all(self) -> Vec<Block> {
        self.header.into_iter().chain(self.blocks).collect()
    }
}

/// Reads a sign's text into its title and paragraphs. Quotes are curled, `--` becomes an en dash
/// and `...` an ellipsis.
pub fn parse_writing(text: &str) -> Vec<Block> {
    parse(text, LineBreaks::Kept).all()
}

pub(crate) fn parse(text: &str, breaks: LineBreaks) -> Parsed {
    let options = Options::ENABLE_SMART_PUNCTUATION
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut parsed = Parsed::default();
    let mut current: Option<Block> = None;
    let mut emphasis = 0;
    let mut metadata: Option<String> = None;
    // Where the open blockquote's blocks begin.
    let mut quote: Option<usize> = None;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)) => {
                metadata = Some(String::new());
            }
            Event::End(TagEnd::MetadataBlock(_)) => {
                let yaml = metadata.take().unwrap_or_default();
                read_frontmatter(&mut parsed, &yaml, range.start);
            }
            Event::Text(text) if metadata.is_some() => {
                metadata.as_mut().unwrap().push_str(&text);
            }
            Event::Start(Tag::Heading {
                level,
                id,
                classes,
                attrs,
            }) => {
                let kind = if level == HeadingLevel::H1 {
                    BlockKind::Title
                } else {
                    BlockKind::Heading
                };
                let mut block = Block::new(kind);
                for class in classes {
                    match &*class {
                        "center" => block.align = Some(Align::Center),
                        _ => parsed.problem(range.start, format!("no class `.{class}`")),
                    }
                }
                if !attrs.is_empty() {
                    parsed.problem(range.start, "a heading has no attributes".into());
                }
                if let Some(label) = id {
                    if parsed.labels.iter().any(|(other, _)| **other == *label) {
                        let message = format!("`{label}` labels an entry already");
                        parsed.problem(range.start, message);
                    } else {
                        if parsed.labels.is_empty() && !parsed.blocks.is_empty() {
                            let message = "text before the first label is in no entry".into();
                            parsed.problem(range.start, message);
                        }
                        parsed.labels.push((label.to_string(), parsed.blocks.len()));
                    }
                }
                current = Some(block);
            }
            Event::Start(Tag::Paragraph) => current = Some(Block::new(BlockKind::Paragraph)),
            Event::End(TagEnd::Heading(_) | TagEnd::Paragraph) => {
                let Some(block) = current.take().filter(|block| !block.spans.is_empty()) else {
                    continue;
                };
                let starts_entry = parsed
                    .labels
                    .last()
                    .is_some_and(|(_, start)| *start == parsed.blocks.len());
                // A heading is one line, so a title of several is several headings in a row,
                // which are one title.
                match parsed.blocks.last_mut() {
                    Some(last)
                        if last.kind == BlockKind::Title
                            && block.kind == BlockKind::Title
                            && !starts_entry =>
                    {
                        last.push("\n", false);
                        for span in block.spans {
                            last.push(&span.text, span.emphasis);
                        }
                    }
                    _ => parsed.blocks.push(block),
                }
            }
            Event::Start(Tag::Emphasis) => emphasis += 1,
            Event::End(TagEnd::Emphasis) => emphasis -= 1,
            Event::Text(text) => {
                if let Some(block) = &mut current {
                    block.push(&text, emphasis > 0);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                let joined = breaks == LineBreaks::Joined && event == Event::SoftBreak;
                if let Some(block) = &mut current {
                    block.push(if joined { " " } else { "\n" }, emphasis > 0);
                }
            }
            Event::Rule => parsed.blocks.push(Block::new(BlockKind::Break)),
            Event::Start(Tag::BlockQuote(_)) => {
                if quote.is_some() {
                    parsed.problem(range.start, "a blockquote within one".into());
                }
                quote = Some(parsed.blocks.len());
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                if let Some(start) = quote.take() {
                    if let Err(message) = read_marker(&mut parsed.blocks, start) {
                        parsed.problem(range.start, message);
                    }
                }
            }
            Event::Start(tag) => {
                let message = format!("not in the subset read: {tag:?}");
                parsed.problem(range.start, message);
            }
            Event::End(_) => {}
            other => {
                let message = format!("not in the subset read: {other:?}");
                parsed.problem(range.start, message);
                if let (Event::Code(text), Some(block)) = (other, &mut current) {
                    block.push(&text, emphasis > 0);
                }
            }
        }
    }
    parsed
}

/// Reads a blockquote's marker, `[!CENTER]` or `[!RIGHT]`, opening its first block: it aligns
/// the blockquote's blocks. Without one, they are a quotation.
fn read_marker(blocks: &mut Vec<Block>, start: usize) -> Result<(), String> {
    let quoted = &mut blocks[start..];
    let marker = quoted
        .first()
        .and_then(|block| block.spans.first())
        .and_then(|span| span.text.strip_prefix("[!"))
        .and_then(|rest| rest.split_once(']'))
        .map(|(marker, _)| marker.to_string());
    let Some(marker) = marker else {
        quoted.iter_mut().for_each(|block| block.quotation = true);
        return Ok(());
    };
    let align = match marker.as_str() {
        "CENTER" => Align::Center,
        "RIGHT" => Align::Right,
        _ => return Err(format!("no marker `[!{marker}]`")),
    };
    quoted
        .iter_mut()
        .for_each(|block| block.align = Some(align));
    let first = &mut quoted[0];
    let rest = first.spans[0].text[marker.len() + 3..]
        .trim_start()
        .to_string();
    if rest.is_empty() {
        first.spans.remove(0);
    } else {
        first.spans[0].text = rest;
    }
    if first.spans.is_empty() {
        blocks.remove(start);
    }
    Ok(())
}

/// Reads frontmatter's `title` and `subtitle`, one `key: value` a line.
fn read_frontmatter(parsed: &mut Parsed, yaml: &str, offset: usize) {
    for line in yaml.lines().filter(|line| !line.trim().is_empty()) {
        let Some((key, value)) = line.split_once(':') else {
            let message = format!("frontmatter is `key: value` lines, not `{line}`");
            parsed.problem(offset, message);
            continue;
        };
        let kind = match key.trim() {
            "title" => BlockKind::Title,
            "subtitle" => BlockKind::Subtitle,
            key => {
                let message = format!("frontmatter has no `{key}`");
                parsed.problem(offset, message);
                continue;
            }
        };
        let mut block = Block::new(kind);
        block.push(value.trim(), false);
        parsed.header.push(block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: BlockKind, text: &str) -> Block {
        let mut block = Block::new(kind);
        block.push(text, false);
        block
    }

    fn texts(blocks: &[Block]) -> Vec<(BlockKind, String)> {
        blocks
            .iter()
            .map(|block| (block.kind, block.text()))
            .collect()
    }

    #[test]
    fn a_plain_phrase_is_one_paragraph() {
        assert_eq!(
            parse_writing("The Crown"),
            [block(BlockKind::Paragraph, "The Crown")]
        );
    }

    #[test]
    fn a_title_over_lines_keeps_their_breaks() {
        assert_eq!(
            parse_writing("# All Washed Up\nLaundry and\nDye Services"),
            [
                block(BlockKind::Title, "All Washed Up"),
                block(BlockKind::Paragraph, "Laundry and\nDye Services"),
            ]
        );
    }

    #[test]
    fn titles_in_a_row_are_one_title_of_several_lines() {
        assert_eq!(
            parse_writing("# The\n# Jolly\n# Jester\n# Inn\n\nRooms"),
            [
                block(BlockKind::Title, "The\nJolly\nJester\nInn"),
                block(BlockKind::Paragraph, "Rooms"),
            ]
        );
    }

    #[test]
    fn emphasis_is_kept_and_quotes_curl() {
        let blocks = parse_writing("Marheim's *finest* ale -- \"cheap\"...");
        assert_eq!(
            blocks[0].spans,
            [
                Span {
                    text: "Marheim\u{2019}s ".into(),
                    emphasis: false
                },
                Span {
                    text: "finest".into(),
                    emphasis: true
                },
                Span {
                    text: " ale \u{2013} \u{201c}cheap\u{201d}\u{2026}".into(),
                    emphasis: false
                },
            ]
        );
    }

    #[test]
    fn blank_lines_separate_paragraphs() {
        assert_eq!(
            texts(&parse_writing(
                "# Heron Creek Armory\n\nEstablished\n\nIn the 12th year."
            )),
            [
                (BlockKind::Title, "Heron Creek Armory".into()),
                (BlockKind::Paragraph, "Established".into()),
                (BlockKind::Paragraph, "In the 12th year.".into()),
            ]
        );
    }

    #[test]
    fn a_document_joins_lines_and_heads_each_entry_with_its_frontmatter() {
        let text = "---\ntitle: Fundamentals\nsubtitle: By Teliander\n---\n\
            ## Book 1 {#Nature}\n\nOne\nline.\n\n---\n\nTwo.\n\n## Book 2 {#Geography}\n\nThree.\n";
        let parsed = parse(text, LineBreaks::Joined);
        assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
        let entries: Vec<_> = parsed
            .entries()
            .map(|(label, blocks)| (label.to_string(), texts(&blocks)))
            .collect();
        let head = [
            (BlockKind::Title, "Fundamentals".to_string()),
            (BlockKind::Subtitle, "By Teliander".to_string()),
        ];
        let nature = [
            (BlockKind::Heading, "Book 1".to_string()),
            (BlockKind::Paragraph, "One line.".into()),
            (BlockKind::Break, String::new()),
            (BlockKind::Paragraph, "Two.".into()),
        ];
        let geography = [
            (BlockKind::Heading, "Book 2".to_string()),
            (BlockKind::Paragraph, "Three.".into()),
        ];
        assert_eq!(
            entries,
            [
                ("Nature".into(), [&head[..], &nature].concat()),
                ("Geography".into(), [&head[..], &geography].concat()),
            ]
        );
    }

    #[test]
    fn a_marker_aligns_its_blockquote_and_a_class_its_heading() {
        let text =
            "# Reward Offered {.center}\n\nBandits.\n\n> [!RIGHT]\n> --Alcaldesa.\n\n> Said.\n";
        let parsed = parse(text, LineBreaks::Joined);
        assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
        let blocks = parsed.all();
        let read: Vec<_> = blocks
            .iter()
            .map(|block| (block.text(), block.align, block.quotation))
            .collect();
        assert_eq!(
            read,
            [
                ("Reward Offered".into(), Some(Align::Center), false),
                ("Bandits.".into(), None, false),
                ("\u{2013}Alcaldesa.".into(), Some(Align::Right), false),
                ("Said.".into(), None, true),
            ]
        );
    }

    #[test]
    fn what_the_subset_does_not_read_is_a_problem() {
        let text = "# A {#A}\n\n# B {#A .left}\n\n> [!NOTE]\n> Hi.\n\n- a list\n\n**bold**\n";
        let messages: Vec<_> = parse(text, LineBreaks::Joined)
            .problems
            .into_iter()
            .map(|problem| problem.message)
            .collect();
        // The list is two problems, its list and its item.
        assert_eq!(messages.len(), 6, "{messages:?}");
        assert!(messages[0].contains("`.left`"));
        assert!(messages[1].contains("`A` labels"));
        assert!(messages[2].contains("`[!NOTE]`"));
    }
}
