//! Reads a dialogue file's text ([dialogue.md](../../../docs/dialogue.md), Format) into its sets,
//! and checks them, before any formula is compiled. Formulas and effects stay source here, each
//! with its offset in the file, so a compile error can name its line.

use std::collections::{HashMap, HashSet};

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// The engine's state names, and the end of a conversation.
pub const INTRO: &str = "@intro";
pub const START: &str = "@start";
pub const END: &str = "@end";
/// The `id` of the screen's way out, which a set's option shadows by taking it.
pub const EXIT: &str = "@exit";

/// Where a conversation goes after an option's reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// It stays in the state it is in.
    Stay,
    State(String),
    End,
}

/// The icon an option shows when its `icon:` names none.
pub const DEFAULT_ICON: &str = "say";

/// Whether `name` can name an icon: a file's stem, without a folder or an extension.
fn is_icon_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The `order:` of an option that sets none.
pub const DEFAULT_ORDER: i32 = 1;

/// The asset path of the icon named `name`.
pub fn icon_path(name: &str) -> String {
    format!("dialogue/icons/{name}.png")
}

/// A formula or effect as written, and where in the file it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub text: String,
    pub offset: usize,
}

/// An option or an intro, as read.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedOption {
    /// Its key ([dialogue.md](../../../docs/dialogue.md), Translation).
    pub key: String,
    /// What the player says; none for an intro.
    pub caption: Option<String>,
    /// What the actor answers, a line to a paragraph.
    pub reply: Vec<String>,
    pub when: Option<Source>,
    pub effect: Option<Source>,
    pub next: Next,
    /// The name of its icon, a file in `assets/dialogue/icons/`.
    pub icon: String,
    pub topic: Option<String>,
    pub note: Option<String>,
    pub id: Option<String>,
    pub once: bool,
    pub repeat: bool,
    /// Where it is listed among its state's options, the lowest first ([`DEFAULT_ORDER`]).
    pub order: i32,
    /// Where it starts in the file.
    pub offset: usize,
}

/// A state's options, its sections pooled.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedState {
    pub name: String,
    pub options: Vec<ParsedOption>,
}

/// A dialogue set, or an entry of remarks, as read.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSet {
    pub label: String,
    pub intros: Vec<ParsedOption>,
    pub states: Vec<ParsedState>,
    /// Flagged `remarks`: an entry of remarks, each a `##` section, rather than states.
    pub is_remarks: bool,
    /// Its remarks, each read as an option with no caption: its lines the reply, its key the
    /// entry's and its id (`village.dialogue#GuardsmanRemarks/festival`).
    pub remarks: Vec<ParsedOption>,
    pub offset: usize,
}

/// What is wrong with a file, located in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub offset: usize,
    pub message: String,
    /// An error drops its set; a warning only reports.
    pub error: bool,
}

/// A file's sets, and what is wrong with them. A set with an error is not among them.
#[derive(Debug, Default)]
pub struct ParsedFile {
    pub sets: Vec<ParsedSet>,
    /// The labels of the sets left out for their errors.
    pub dropped: Vec<String>,
    pub problems: Vec<Problem>,
}

/// The line and column, from 1, of `offset` in `text`.
pub fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.len() - before.rfind('\n').map_or(0, |at| at + 1) + 1;
    (line, column)
}

/// Reads `text`, the file whose keys begin `stem` (`village.dialogue`).
pub fn parse(stem: &str, text: &str) -> ParsedFile {
    let mut reader = Reader {
        stem,
        sets: Vec::new(),
        problems: Vec::new(),
        set_problems: Vec::new(),
        seen: HashSet::new(),
    };
    reader.read(text);
    reader.finish()
}

/// A set being read, and the errors found in it.
struct OpenSet {
    set: ParsedSet,
    errors: bool,
}

/// What text a paragraph's or caption's events are gathered into.
#[derive(Default)]
struct Inline {
    text: String,
    /// It held something other than one code span, so it is not a control line.
    plain: bool,
    code_spans: usize,
}

impl Inline {
    /// Adds `chunk`, without a second space where a comment stood between two.
    fn push(&mut self, chunk: &str) {
        let chunk = if self.text.ends_with(' ') {
            chunk.trim_start_matches(' ')
        } else {
            chunk
        };
        self.text.push_str(chunk);
    }
}

/// `html` without its comments; none if one is not closed.
fn without_comments(html: &str) -> Option<String> {
    let mut kept = String::new();
    let mut rest = html;
    while let Some((before, comment)) = rest.split_once("<!--") {
        kept.push_str(before);
        rest = comment.split_once("-->")?.1;
    }
    kept.push_str(rest);
    Some(kept)
}

/// The icon opening `caption`, as `[!ask]`, and the caption after it.
fn leading_icon(caption: &str) -> (Option<&str>, &str) {
    match caption.strip_prefix("[!").and_then(|c| c.split_once(']')) {
        Some((icon, caption)) => (Some(icon), caption.trim_start()),
        None => (None, caption),
    }
}

struct Reader<'a> {
    stem: &'a str,
    sets: Vec<OpenSet>,
    problems: Vec<Problem>,
    /// Per set, by index in `sets`, whether a problem was an error.
    set_problems: Vec<(usize, Problem)>,
    /// The properties the open option has set, in whichever of its fenced blocks.
    seen: HashSet<String>,
}

impl Reader<'_> {
    fn read(&mut self, text: &str) {
        let options = Options::ENABLE_HEADING_ATTRIBUTES | Options::ENABLE_SMART_PUNCTUATION;
        let mut state: Option<String> = None;
        let mut option: Option<ParsedOption> = None;
        let mut inline: Option<Inline> = None;
        let mut heading: Option<(HeadingLevel, Option<String>, usize)> = None;
        let mut quote: Option<(usize, Vec<String>)> = None;
        let mut fence: Option<usize> = None;
        let mut html = String::new();
        let mut paragraph_start = 0;
        // Nested blocks the format has no place for.
        let mut foreign = 0usize;

        for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
            if foreign > 0 {
                match event {
                    Event::Start(_) => foreign += 1,
                    Event::End(_) => foreign -= 1,
                    _ => {}
                }
                continue;
            }
            match event {
                Event::Start(Tag::Heading { level, id, .. }) => {
                    self.close_option(&mut option, state.as_deref());
                    heading = Some((level, id.map(|id| id.to_string()), range.start));
                    inline = Some(Inline::default());
                }
                Event::End(TagEnd::Heading(_)) => {
                    let (level, id, at) = heading.take().expect("a heading open");
                    let title = inline.take().unwrap_or_default().text;
                    match level {
                        HeadingLevel::H1 => {
                            state = None;
                            self.open_set(id, at);
                        }
                        HeadingLevel::H2 if self.in_remarks() => {
                            state = self.open_remark(title.trim(), at);
                            if state.is_some() {
                                option = Some(self.new_intro(at));
                            }
                        }
                        HeadingLevel::H2 => {
                            state = self.open_state(title.trim(), at);
                            if state.as_deref() == Some(INTRO) {
                                option = Some(self.new_intro(at));
                            }
                        }
                        _ => self.error(at, "Only `#` sets and `##` states are headings here"),
                    }
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    self.close_option(&mut option, state.as_deref());
                    quote = Some((range.start, Vec::new()));
                }
                Event::End(TagEnd::BlockQuote(_)) => {
                    let (at, captions) = quote.take().expect("a quote open");
                    let caption = captions.join(" ");
                    let (icon, caption) = leading_icon(&caption);
                    match state.as_deref() {
                        _ if self.in_remarks() => {
                            self.error(at, "An entry of remarks has no options")
                        }
                        None => self.error(at, "An option outside a state"),
                        Some(INTRO) => self.error(at, "An intro has no caption"),
                        Some(_) if caption.is_empty() => self.error(at, "An option has no caption"),
                        Some(_) => {
                            let mut opened = self.new_option(caption.to_owned(), at);
                            if let Some(icon) = icon {
                                // So an `icon:` as well is one set twice.
                                self.seen.insert("icon".into());
                                if is_icon_name(icon) {
                                    opened.icon = icon.to_owned();
                                } else {
                                    self.error(at, &format!("Not an icon's name: {icon}"));
                                }
                            }
                            option = Some(opened);
                        }
                    }
                }
                Event::Start(Tag::Paragraph) => {
                    inline = Some(Inline::default());
                    paragraph_start = range.start;
                }
                Event::End(TagEnd::Paragraph) => {
                    let line = inline.take().unwrap_or_default();
                    let text = line.text.trim().to_owned();
                    if let Some((_, captions)) = &mut quote {
                        captions.push(text);
                    } else if line.code_spans == 1 && !line.plain {
                        let word = text.split_whitespace().next().unwrap_or_default();
                        let message = if matches!(word, "if" | "else" | "endif") {
                            "A variant's control line; variants are not supported yet"
                        } else {
                            "Code on one line; properties go between two lines of ```"
                        };
                        self.error(paragraph_start, message);
                    } else if let Some(option) = &mut option {
                        option.reply.push(text);
                    } else if !text.is_empty() {
                        self.error(paragraph_start, "A line outside an option");
                    }
                }
                Event::Text(chunk) if fence.is_some() => match &mut option {
                    Some(option) => self.properties(option, &chunk, range.start),
                    None if state.is_none() && self.at_entry_start() => {
                        self.entry_properties(&chunk, range.start)
                    }
                    None => self.error(range.start, "Properties outside an option"),
                },
                Event::Text(chunk) => {
                    if let Some(inline) = &mut inline {
                        inline.push(&chunk);
                        inline.plain |= !chunk.trim().is_empty();
                    }
                }
                Event::Code(chunk) => {
                    if let Some(inline) = &mut inline {
                        inline.text.push_str(&chunk);
                        inline.code_spans += 1;
                    }
                }
                Event::SoftBreak | Event::HardBreak => {
                    if let Some(inline) = &mut inline {
                        inline.push(" ");
                    }
                }
                // Comments are skipped, and any other HTML is an error. Markdown ends a comment's
                // block with the line that closes it, so text after it there is no paragraph.
                Event::Start(Tag::HtmlBlock) => html.clear(),
                Event::Html(chunk) => html.push_str(&chunk),
                Event::End(TagEnd::HtmlBlock) => match without_comments(&html) {
                    None => self.error(range.start, "A comment with no `-->` to close it"),
                    Some(rest) if rest.trim().is_empty() => {}
                    Some(_) if html.trim_start().starts_with("<!--") => self.error(
                        range.start,
                        "Text on the line that closes a comment; it goes on the next",
                    ),
                    Some(_) => self.error(range.start, "Not part of the dialogue format"),
                },
                Event::InlineHtml(chunk) if chunk.starts_with("<!--") => {}
                Event::InlineHtml(_) => self.error(range.start, "Not part of the dialogue format"),
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
                    fence = Some(range.start);
                }
                Event::End(TagEnd::CodeBlock) => fence = None,
                // Emphasis and links are read as their text.
                Event::Start(
                    Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. },
                )
                | Event::End(
                    TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link,
                ) => {}
                Event::Start(_) => {
                    self.error(range.start, "Not part of the dialogue format");
                    foreign = 1;
                }
                Event::Rule => self.error(range.start, "Not part of the dialogue format"),
                _ => {}
            }
        }
        self.close_option(&mut option, state.as_deref());
    }

    fn open_set(&mut self, id: Option<String>, at: usize) {
        let label = match id {
            Some(label) if !label.is_empty() => label,
            _ => {
                self.problems.push(Problem {
                    offset: at,
                    message: "A set's heading needs a label, as `# Guardsman {#Guardsman}`".into(),
                    error: true,
                });
                // Read on, so its own problems are found, but never kept.
                String::new()
            }
        };
        let errors = label.is_empty();
        self.sets.push(OpenSet {
            set: ParsedSet {
                label,
                intros: Vec::new(),
                states: Vec::new(),
                is_remarks: false,
                remarks: Vec::new(),
                offset: at,
            },
            errors,
        });
    }

    /// The state a `##` heading opens, if it can.
    fn open_state(&mut self, name: &str, at: usize) -> Option<String> {
        if self.sets.is_empty() {
            self.problems.push(Problem {
                offset: at,
                message: "A state outside a set".into(),
                error: true,
            });
            return None;
        }
        if name.is_empty() {
            self.error(at, "A state needs a name");
            return None;
        }
        if name.starts_with('@') && name != INTRO && name != START {
            self.error(at, &format!("{name} is not a state the engine defines"));
            return None;
        }
        Some(name.to_owned())
    }

    /// Whether the entry being read is one of remarks.
    fn in_remarks(&self) -> bool {
        self.sets.last().is_some_and(|open| open.set.is_remarks)
    }

    /// Whether the entry being read has no section yet, where its own properties go.
    fn at_entry_start(&self) -> bool {
        self.sets.last().is_some_and(|open| {
            open.set.intros.is_empty() && open.set.states.is_empty() && open.set.remarks.is_empty()
        })
    }

    /// Reads a fenced block before an entry's first section: its flags, of which `remarks` is
    /// the one.
    fn entry_properties(&mut self, block: &str, start: usize) {
        let mut offset = start;
        for line in block.split_inclusive('\n') {
            let at = offset + (line.len() - line.trim_start().len());
            offset += line.len();
            match line.trim() {
                "" => {}
                "remarks" => match self.sets.last_mut() {
                    Some(open) if open.set.is_remarks => {
                        self.error(at, "remarks is set twice");
                    }
                    Some(open) => open.set.is_remarks = true,
                    None => {}
                },
                other => self.error(at, &format!("Not a property of an entry: {other}")),
            }
        }
    }

    /// The remark a `##` heading opens in an entry of remarks, by its id, if it can.
    fn open_remark(&mut self, id: &str, at: usize) -> Option<String> {
        if id.is_empty() {
            self.error(at, "A remark needs an id");
            return None;
        }
        if id.starts_with('@') {
            self.error(at, &format!("A remark's id cannot begin with @: {id}"));
            return None;
        }
        Some(id.to_owned())
    }

    fn key_prefix(&self) -> String {
        let label = self.sets.last().map_or("", |open| &open.set.label);
        format!("{}#{label}", self.stem)
    }

    fn new_intro(&self, at: usize) -> ParsedOption {
        ParsedOption {
            key: String::new(),
            caption: None,
            reply: Vec::new(),
            when: None,
            effect: None,
            next: Next::State(START.into()),
            icon: DEFAULT_ICON.into(),
            topic: None,
            note: None,
            id: None,
            once: false,
            repeat: false,
            order: DEFAULT_ORDER,
            offset: at,
        }
    }

    fn new_option(&self, caption: String, at: usize) -> ParsedOption {
        ParsedOption {
            caption: Some(caption),
            next: Next::Stay,
            ..self.new_intro(at)
        }
    }

    /// Files the option or intro read so far under its state, with its key.
    fn close_option(&mut self, option: &mut Option<ParsedOption>, state: Option<&str>) {
        self.seen.clear();
        let (Some(mut option), Some(state)) = (option.take(), state) else {
            return;
        };
        let prefix = self.key_prefix();
        let Some(open) = self.sets.last_mut() else {
            return;
        };
        if open.set.is_remarks {
            option.key = format!("{prefix}/{state}");
            option.id = Some(state.to_owned());
            open.set.remarks.push(option);
            return;
        }
        if state == INTRO {
            let ordinal = open.set.intros.len() + 1;
            let name = option.id.clone().unwrap_or_else(|| ordinal.to_string());
            option.key = format!("{prefix}/{INTRO}/{name}");
            open.set.intros.push(option);
            return;
        }
        let name = option
            .id
            .clone()
            .or_else(|| option.caption.clone())
            .unwrap_or_default();
        option.key = format!("{prefix}/{state}/{name}");
        match open.set.states.iter_mut().find(|s| s.name == state) {
            Some(existing) => existing.options.push(option),
            None => open.set.states.push(ParsedState {
                name: state.to_owned(),
                options: vec![option],
            }),
        }
    }

    /// Reads a fenced block's lines into `option`'s properties.
    fn properties(&mut self, option: &mut ParsedOption, block: &str, start: usize) {
        let mut offset = start;
        for line in block.split_inclusive('\n') {
            let at = offset + (line.len() - line.trim_start().len());
            offset += line.len();
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (key, value) = match line.split_once(':') {
                Some((key, value)) => (key.trim(), Some(value.trim())),
                None => (line, None),
            };
            let value_at = value.map_or(at, |value| {
                let after_key = &block[at - start..];
                at + after_key.find(value).unwrap_or(0)
            });
            if !self.seen.insert(key.to_owned()) {
                self.error(at, &format!("{key} is set twice"));
                continue;
            }
            let remark = self.in_remarks();
            let problem = match (key, value) {
                _ if remark && !matches!(key, "topic" | "note") => {
                    Some(format!("Not a property of a remark: {key}"))
                }
                ("once", None) => {
                    option.once = true;
                    None
                }
                ("repeat", None) => {
                    option.repeat = true;
                    None
                }
                (_, None) => Some(format!("Unknown flag: {key}")),
                (_, Some("")) => Some(format!("{key} has no value")),
                ("when", Some(value)) => {
                    option.when = Some(source(value, value_at));
                    None
                }
                ("effect", Some(value)) => {
                    option.effect = Some(source(value, value_at));
                    None
                }
                ("topic", Some(value)) => {
                    option.topic = Some(value.to_owned());
                    None
                }
                ("note", Some(value)) => {
                    option.note = Some(value.to_owned());
                    None
                }
                ("id", Some(value)) => {
                    option.id = Some(value.to_owned());
                    None
                }
                ("order", Some(_)) if option.caption.is_none() => {
                    Some("An intro has no order: the first whose `when` holds is taken".into())
                }
                ("order", Some(value)) => match value.parse() {
                    Ok(order) => {
                        option.order = order;
                        None
                    }
                    Err(_) => Some(format!("Not a whole number: {value}")),
                },
                ("icon", Some(value)) if is_icon_name(value) => {
                    option.icon = value.to_owned();
                    None
                }
                ("icon", Some(value)) => Some(format!("Not an icon's name: {value}")),
                ("next", Some(value)) => match next(value) {
                    Ok(next) => {
                        option.next = next;
                        None
                    }
                    Err(message) => Some(message),
                },
                _ => Some(format!("Unknown property: {key}")),
            };
            if let Some(message) = problem {
                self.error(at, &message);
            }
        }
    }

    /// An error in the set being read, which drops it.
    fn error(&mut self, offset: usize, message: &str) {
        let problem = Problem {
            offset,
            message: message.to_owned(),
            error: true,
        };
        match self.sets.len() {
            0 => self.problems.push(problem),
            count => self.set_problems.push((count - 1, problem)),
        }
    }

    /// Checks each set, files its problems, and keeps the sets without errors.
    fn finish(mut self) -> ParsedFile {
        let sets: Vec<ParsedSet> = self.sets.iter().map(|open| open.set.clone()).collect();
        for (index, problem) in check(&sets) {
            self.set_problems.push((index, problem));
        }
        self.set_problems.sort_by_key(|(_, problem)| problem.offset);
        for (index, problem) in self.set_problems {
            if problem.error {
                self.sets[index].errors = true;
            }
            self.problems.push(problem);
        }
        self.problems.sort_by_key(|problem| problem.offset);
        let mut file = ParsedFile {
            problems: self.problems,
            ..Default::default()
        };
        for OpenSet { set, errors } in self.sets {
            if !errors {
                file.sets.push(set);
            } else if !set.label.is_empty() {
                file.dropped.push(set.label);
            }
        }
        file
    }
}

fn source(text: &str, offset: usize) -> Source {
    Source {
        text: text.to_owned(),
        offset,
    }
}

fn next(value: &str) -> Result<Next, String> {
    match value {
        END => Ok(Next::End),
        START => Ok(Next::State(START.into())),
        name if name.starts_with('@') => Err(format!("{name} is not a state the engine defines")),
        name => Ok(Next::State(name.to_owned())),
    }
}

/// The checks across a file's sets ([dialogue.md](../../../docs/dialogue.md), Checks), each
/// problem with the index of its set.
fn check(sets: &[ParsedSet]) -> Vec<(usize, Problem)> {
    let mut problems = Vec::new();
    let defined: HashSet<&str> = sets
        .iter()
        .flat_map(|set| set.states.iter().map(|state| state.name.as_str()))
        .chain([START])
        .collect();
    let reached: HashSet<&str> = sets
        .iter()
        .flat_map(|set| {
            set.intros
                .iter()
                .chain(set.states.iter().flat_map(|state| &state.options))
        })
        .filter_map(|option| match &option.next {
            Next::State(name) => Some(name.as_str()),
            _ => None,
        })
        .chain([START])
        .collect();
    for (index, set) in sets.iter().enumerate() {
        let mut problem = |offset, message: String, error| {
            problems.push((
                index,
                Problem {
                    offset,
                    message,
                    error,
                },
            ));
        };
        let mut ids: HashSet<&str> = HashSet::new();
        for remark in &set.remarks {
            let id = remark.id.as_deref().unwrap_or_default();
            if !ids.insert(id) {
                problem(
                    remark.offset,
                    format!("Another remark has the id {id}"),
                    true,
                );
            }
            if remark.reply.is_empty() {
                problem(remark.offset, format!("The remark {id} has no line"), true);
            }
        }
        let mut unconditional = false;
        for intro in &set.intros {
            if unconditional {
                problem(
                    intro.offset,
                    "An intro after one with no `when:`, which is always taken first".into(),
                    false,
                );
            }
            unconditional |= intro.when.is_none();
            if intro.once && intro.id.is_none() {
                problem(intro.offset, "A `once` intro needs an `id:`".into(), true);
            }
        }
        for state in &set.states {
            if !reached.contains(state.name.as_str()) {
                let at = state.options.first().map_or(set.offset, |o| o.offset);
                problem(
                    at,
                    format!("No option reaches the state {}", state.name),
                    true,
                );
            }
            let mut keys: HashMap<&str, usize> = HashMap::new();
            for option in &state.options {
                if keys.insert(option.key.as_str(), option.offset).is_some() {
                    problem(
                        option.offset,
                        format!(
                            "Another option in {} has the key {}",
                            state.name, option.key
                        ),
                        true,
                    );
                }
            }
        }
        for option in set
            .intros
            .iter()
            .chain(set.states.iter().flat_map(|state| &state.options))
        {
            if let Next::State(name) = &option.next {
                if !defined.contains(name.as_str()) {
                    problem(option.offset, format!("No state is named {name}"), true);
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn errors(file: &ParsedFile, text: &str) -> Vec<String> {
        file.problems
            .iter()
            .map(|problem| {
                let (line, column) = line_column(text, problem.offset);
                format!("{line}:{column} {}", problem.message)
            })
            .collect()
    }

    const GUARD: &str = r#"# Guardsman {#Guardsman}

## @intro

```
when: alert
next: lunch
```

Did you find my lunch?

## @intro

Something I can do for you?

## @start

> What do you mean by "expeditioners"?

```
icon: ask
next: expeditioners
```

No better than grave robbers, that's what!

Always pokin' around in old tombs,
takin' stuff what don't belong to them.

## expeditioners

> Do you have a lot of problems with expeditioners?

(TBW)

> Let's talk about something else.

```
repeat
next: @start
```

## lunch

> Not yet.

```
effect: ring(self, 2)
next: @end
```

## @start

> Goodbye.

Actually, before you go...

```
id: @exit
next: lunch
```
"#;

    #[test]
    fn a_set_reads_into_intros_and_pooled_states() {
        let file = parse("village.dialogue", GUARD);
        assert_eq!(errors(&file, GUARD), Vec::<String>::new());
        let [set] = &file.sets[..] else {
            panic!("one set: {:?}", file.sets);
        };
        assert_eq!(set.label, "Guardsman");
        assert_eq!(set.intros.len(), 2);
        assert_eq!(set.intros[0].reply, ["Did you find my lunch?"]);
        assert_eq!(set.intros[0].when.as_ref().unwrap().text, "alert");
        assert_eq!(set.intros[0].next, Next::State("lunch".into()));
        assert_eq!(set.intros[1].next, Next::State(START.into()));
        assert_eq!(set.intros[1].key, "village.dialogue#Guardsman/@intro/2");

        let names: Vec<_> = set.states.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, [START, "expeditioners", "lunch"]);
        // Two `## @start` sections are one state, in order.
        let start = &set.states[0];
        assert_eq!(start.options.len(), 2);
        let ask = &start.options[0];
        assert_eq!(
            ask.caption.as_deref(),
            Some("What do you mean by \u{201c}expeditioners\u{201d}?")
        );
        assert_eq!(ask.icon, "ask");
        assert_eq!(start.options[1].icon, DEFAULT_ICON);
        // A soft break inside a paragraph is a space; the line is the paragraph.
        assert_eq!(
            ask.reply[1],
            "Always pokin\u{2019} around in old tombs, takin\u{2019} stuff what don\u{2019}t belong to them."
        );
        // Properties after the reply count as well as before it.
        let exit = &start.options[1];
        assert_eq!(exit.id.as_deref(), Some(EXIT));
        assert_eq!(exit.next, Next::State("lunch".into()));
        assert_eq!(exit.key, "village.dialogue#Guardsman/@start/@exit");
        assert_eq!(exit.reply, ["Actually, before you go\u{2026}"]);

        let something_else = &set.states[1].options[1];
        assert!(something_else.repeat);
        assert!(something_else.reply.is_empty());
        assert_eq!(something_else.next, Next::State(START.into()));
        let effect = set.states[2].options[0].effect.as_ref().unwrap();
        assert_eq!(effect.text, "ring(self, 2)");
        assert_eq!(&GUARD[effect.offset..effect.offset + 4], "ring");
        assert_eq!(set.states[2].options[0].next, Next::End);
    }

    fn problems_of(text: &str) -> (Vec<String>, usize) {
        let file = parse("t.dialogue", text);
        (errors(&file, text), file.sets.len())
    }

    #[test]
    fn mistakes_are_errors_located_in_the_file() {
        let cases = [
            (
                "# A {#A}\n\n## @middle\n",
                "3:1 @middle is not a state the engine defines",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```\nnext: @intro\n```\n",
                "8:1 @intro is not a state the engine defines",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```\nnext: nowhere\n```\n",
                "5:1 No state is named nowhere",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n## lost\n\n> Lost.\n",
                "9:1 No option reaches the state lost",
            ),
            (
                "# A {#A}\n\n## @intro\n\n```\nonce\n```\n\nHello.\n",
                "3:1 A `once` intro needs an `id:`",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n> Hi.\n",
                "7:1 Another option in @start has the key t.dialogue#A/@start/Hi.",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```\nrepeat\nrepeat\n```\n",
                "9:1 repeat is set twice",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```\nnext: @end\nnext: @start\n```\n",
                "9:1 next is set twice",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```\ncolour: red\n```\n",
                "8:1 Unknown property: colour",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```\norder: first\n```\n",
                "8:1 Not a whole number: first",
            ),
            (
                "# A {#A}\n\n## @intro\n\n```\norder: 0\n```\n\nHello.\n",
                "6:1 An intro has no order: the first whose `when` holds is taken",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```\nicon: ../ask\n```\n",
                "8:1 Not an icon's name: ../ask",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n`if alert`\n\nHello.\n",
                "7:1 A variant's control line; variants are not supported yet",
            ),
            (
                "# A {#A}\n\n## @start\n\nHello.\n",
                "5:1 A line outside an option",
            ),
            (
                "# A\n\n## @start\n\n> Hi.\n",
                "1:1 A set's heading needs a label, as `# Guardsman {#Guardsman}`",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n- a list\n",
                "7:1 Not part of the dialogue format",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n```next: @end```\n",
                "7:1 Code on one line; properties go between two lines of ```",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n<!-- x --> Hello.\n",
                "7:1 Text on the line that closes a comment; it goes on the next",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n<!-- x\n\nHello.\n",
                "7:1 A comment with no `-->` to close it",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\n<div>Hello.</div>\n",
                "7:1 Not part of the dialogue format",
            ),
            (
                "# A {#A}\n\n## @start\n\n> Hi.\n\nHello<br>there.\n",
                "7:6 Not part of the dialogue format",
            ),
            (
                "# A {#A}\n\n## @start\n\n> [!ask] Hi.\n\n```\nicon: say\n```\n",
                "8:1 icon is set twice",
            ),
            (
                "# A {#A}\n\n## @start\n\n> [!../ask] Hi.\n",
                "5:1 Not an icon's name: ../ask",
            ),
            (
                "# A {#A}\n\n## @start\n\n> [!ask]\n",
                "5:1 An option has no caption",
            ),
        ];
        for (text, message) in cases {
            let (problems, sets) = problems_of(text);
            assert_eq!(problems, [message], "{text}");
            assert_eq!(sets, 0, "a set with an error is dropped: {text}");
        }
    }

    #[test]
    fn an_intro_after_an_unconditional_one_is_a_warning() {
        let text = "# A {#A}\n\n## @intro\n\nHello.\n\n## @intro\n\nHi.\n";
        let (problems, sets) = problems_of(text);
        assert_eq!(
            problems,
            ["7:1 An intro after one with no `when:`, which is always taken first"]
        );
        assert_eq!(sets, 1, "a warning keeps the set");
    }

    #[test]
    fn an_error_drops_only_its_set() {
        let text = "# A {#A}\n\n## @start\n\n> Hi.\n\n# B {#B}\n\n## @middle\n";
        let file = parse("t.dialogue", text);
        assert_eq!(file.sets.len(), 1);
        assert_eq!(file.sets[0].label, "A");
        assert_eq!(file.dropped, ["B"]);
    }

    #[test]
    fn comments_are_skipped() {
        let text = "<!-- a draft -->\n\n# A {#A}\n\n## @start\n\n<!-- one\n\ntwo -->\n> Hi <!-- x --> there.\n\n<!-- TBW -->\nHello <!-- y -->\nyou.\n";
        let file = parse("t.dialogue", text);
        assert_eq!(errors(&file, text), Vec::<String>::new());
        let option = &file.sets[0].states[0].options[0];
        assert_eq!(option.caption.as_deref(), Some("Hi there."));
        assert_eq!(option.reply, ["Hello you."]);
    }

    #[test]
    fn an_icon_may_open_a_caption() {
        // `note` is one of GitHub's own alerts, which read no differently.
        let text = "# A {#A}\n\n## @start\n\n> [!ask] Who?\n\n> [!note]\n> What?\n";
        let file = parse("t.dialogue", text);
        assert_eq!(errors(&file, text), Vec::<String>::new());
        let [who, what] = &file.sets[0].states[0].options[..] else {
            panic!("two options: {:?}", file.sets);
        };
        assert_eq!(who.icon, "ask");
        assert_eq!(who.caption.as_deref(), Some("Who?"));
        assert_eq!(who.key, "t.dialogue#A/@start/Who?");
        assert_eq!(what.icon, "note");
        assert_eq!(what.caption.as_deref(), Some("What?"));
    }

    const REMARKS: &str = r#"# Guardsman's remarks {#GuardsmanRemarks}

```
remarks
```

## festival

```
topic: tambry.festival
note: the bumbee faire
```

Have you come for the festival?

## peaceful

This is a peaceful town.

I'd like to keep it that way.
"#;

    #[test]
    fn an_entry_of_remarks_reads_each_remark_by_its_id() {
        let file = parse("playground.dialogue", REMARKS);
        assert_eq!(errors(&file, REMARKS), Vec::<String>::new());
        let [entry] = &file.sets[..] else {
            panic!("one entry: {:?}", file.sets);
        };
        assert!(entry.is_remarks);
        assert!(entry.states.is_empty() && entry.intros.is_empty());
        let [festival, peaceful] = &entry.remarks[..] else {
            panic!("two remarks: {:?}", entry.remarks);
        };
        assert_eq!(
            festival.key,
            "playground.dialogue#GuardsmanRemarks/festival"
        );
        assert_eq!(festival.reply, ["Have you come for the festival?"]);
        assert_eq!(festival.topic.as_deref(), Some("tambry.festival"));
        assert_eq!(festival.note.as_deref(), Some("the bumbee faire"));
        assert_eq!(
            peaceful.reply,
            [
                "This is a peaceful town.",
                "I\u{2019}d like to keep it that way."
            ]
        );
    }

    #[test]
    fn mistakes_in_remarks_are_errors() {
        let head = "# R {#R}\n\n```\nremarks\n```\n\n";
        let cases = [
            (
                "## a\n\nHi.\n\n## a\n\nHo.\n",
                "11:1 Another remark has the id a",
            ),
            ("## a\n\n## b\n\nHo.\n", "7:1 The remark a has no line"),
            (
                "## a\n\nHi.\n\n> Ho.\n",
                "11:1 An entry of remarks has no options",
            ),
            (
                "## a\n\n```\nnext: b\n```\n\nHi.\n",
                "10:1 Not a property of a remark: next",
            ),
            ("## @a\n", "7:1 A remark's id cannot begin with @: @a"),
            ("Hi.\n", "7:1 A line outside an option"),
        ];
        for (body, message) in cases {
            let text = format!("{head}{body}");
            let (problems, sets) = problems_of(&text);
            assert_eq!(problems, [message], "{text}");
            assert_eq!(sets, 0, "an entry with an error is dropped: {text}");
        }
        let (problems, _) = problems_of("# A {#A}\n\n```\ncast: A, B\n```\n");
        assert_eq!(problems, ["4:1 Not a property of an entry: cast: A, B"]);
    }

    #[test]
    fn states_reach_across_a_files_sets() {
        // B adds an option to A's `deeper`, which only A reaches.
        let text = "# A {#A}\n\n## @start\n\n> On.\n\n```\nnext: deeper\n```\n\n## deeper\n\n> Back.\n\n```\nnext: @start\n```\n\n# B {#B}\n\n## deeper\n\n> More.\n";
        let (problems, sets) = problems_of(text);
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(sets, 2);
    }
}
