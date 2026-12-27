//! A dialogue file as an asset: its sets, each a labeled asset named `file#Label` (D148), their
//! formulas and effects compiled as the file loads.

use std::sync::Arc;

use bevy::{
    asset::{io::Reader, AssetLoader, AssetPath, LoadContext},
    prelude::*,
};
use panoply_saga::{
    compile_effect, compile_formula, format_span, CompilationError, ExprType, Formula, HostState,
    LoadContextResolver, ModuleResolver, SagaHost, ScriptModule,
};
use thiserror::Error;

use crate::format::{self, icon_path, line_column, Next, ParsedOption, ParsedSet, Source};

/// A file of dialogue sets, each a labeled asset of it.
#[derive(Asset, TypePath, Debug, Default)]
pub struct DialogueFile {
    pub sets: Vec<Handle<DialogueSet>>,
}

/// One set: the intros and the states its actor draws on ([dialogue.md](../../../docs/dialogue.md),
/// Model); or an entry of remarks, which `Speak` goals name one by one.
#[derive(Asset, TypePath)]
pub struct DialogueSet {
    /// `village.dialogue#Guardsman`, which its options' keys begin with.
    pub key: String,
    pub intros: Vec<DialogueOption>,
    pub states: Vec<DialogueState>,
    pub remarks: Vec<Remark>,
}

/// A remark: lines an actor says unasked, shown in turn on the remark line.
#[derive(Clone, Debug)]
pub struct Remark {
    /// `playground.dialogue#GuardsmanRemarks/festival`.
    pub key: String,
    /// Its `##` heading, by which a `Speak` names it.
    pub id: String,
    pub lines: Vec<String>,
    /// What the player learns of by hearing it.
    pub topic: Option<String>,
    pub note: Option<String>,
}

impl DialogueSet {
    /// The options of the state named `name`, if the set has it.
    pub fn state(&self, name: &str) -> Option<&DialogueState> {
        self.states.iter().find(|state| state.name == name)
    }

    /// The remark whose id is `id`, if the entry has it.
    pub fn remark(&self, id: &str) -> Option<&Remark> {
        self.remarks.iter().find(|remark| remark.id == id)
    }

    /// The names of the icons its options show, each once.
    pub fn icons(&self) -> Vec<String> {
        let mut icons: Vec<String> = Vec::new();
        let options = self.states.iter().flat_map(|state| &state.options);
        for option in options.filter(|option| option.caption.is_some()) {
            if !icons.contains(&option.icon) {
                icons.push(option.icon.clone());
            }
        }
        icons
    }
}

pub struct DialogueState {
    pub name: String,
    pub options: Vec<DialogueOption>,
}

/// An option, or an intro, which has no caption.
#[derive(Clone)]
pub struct DialogueOption {
    pub key: String,
    pub caption: Option<String>,
    pub reply: Vec<String>,
    /// Whether it is offered, asked as the menu opens, with the speaker as `self`.
    pub when: Option<Formula<bool>>,
    /// Run as it is chosen, before its reply, with the speaker as `self` (D162).
    pub effect: Option<Arc<ScriptModule>>,
    pub next: Next,
    /// The name of its icon, a file in `assets/dialogue/icons/`.
    pub icon: String,
    pub topic: Option<String>,
    pub note: Option<String>,
    pub id: Option<String>,
    pub once: bool,
    pub repeat: bool,
    /// Where it is listed among its state's options, the lowest first.
    pub order: i32,
}

impl DialogueOption {
    /// Whether it is offered to `speaker` now. One whose `when` fails to evaluate is not.
    pub fn enabled(&self, world: &World, host: &HostState, speaker: Entity) -> bool {
        self.when
            .as_ref()
            .is_none_or(|when| when.evaluate(world, host, speaker).unwrap_or(false))
    }

    /// Runs its effect on `speaker`, applying what it writes.
    pub fn perform(&self, world: &mut World, host: &HostState, speaker: Entity) {
        let Some(effect) = &self.effect else {
            return;
        };
        match effect.run_effect(world, host, speaker, 0) {
            Ok(writes) => writes.apply(world),
            Err(err) => error!("{}: its effect failed on {speaker}: {err}", self.key),
        }
    }
}

/// Reads `*.dialogue.md` files.
#[derive(TypePath)]
pub struct DialogueLoader {
    pub(crate) host: SagaHost,
}

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum DialogueLoaderError {
    #[error("Could not load a dialogue file: {0}")]
    Io(#[from] std::io::Error),
    #[error("A dialogue file is not UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}

impl AssetLoader for DialogueLoader {
    type Asset = DialogueFile;
    type Error = DialogueLoaderError;
    type Settings = ();

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let text = String::from_utf8(bytes)?;
        let path = load_context.path().to_string();
        let mut file = DialogueFile::default();
        let mut missing = Vec::new();
        let mut resolver = LoadContextResolver::new(load_context);
        let sets = read_sets(&path, &text, self.host.get(), &mut resolver).await;
        'sets: for (label, set) in sets {
            for icon in set.icons() {
                let icon_file = AssetPath::from(icon_path(&icon));
                if missing.contains(&icon) || load_context.read_asset(icon_file).await.is_err() {
                    error!(
                        "{path}#{label} is not loaded: its icon `{icon}` names no file in \
                        assets/dialogue/icons/"
                    );
                    missing.push(icon);
                    continue 'sets;
                }
            }
            file.sets.push(load_context.add_labeled_asset(label, set));
        }
        Ok(file)
    }

    fn extensions(&self) -> &[&str] {
        &["dialogue.md"]
    }
}

/// The sets of `text`, the file at `path`, by label, with what is wrong with them logged. A set
/// with an error, a formula that does not compile among them, is left out. `resolver` finds the
/// modules its formulas and effects name.
pub async fn read_sets(
    path: &str,
    text: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
) -> Vec<(String, DialogueSet)> {
    let (sets, problems) = compile_sets(path, text, host, resolver).await;
    for (message, error) in problems {
        if error {
            error!("{message}");
        } else {
            warn!("{message}");
        }
    }
    sets
}

/// The sets of `text`, and what is wrong with it, each located in the file and flagged if it is
/// an error, then a line naming each set left out.
pub async fn compile_sets(
    path: &str,
    text: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
) -> (Vec<(String, DialogueSet)>, Vec<(String, bool)>) {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let parsed = format::parse(stem, text);
    let mut problems: Vec<(String, bool)> = parsed
        .problems
        .iter()
        .map(|problem| {
            let (line, column) = line_column(text, problem.offset);
            let message = format!("{path}:{line}:{column} {}", problem.message);
            (message, problem.error)
        })
        .collect();
    let mut sets = Vec::new();
    let mut dropped = parsed.dropped;
    for set in parsed.sets {
        let label = set.label.clone();
        match compile_set(path, text, host, resolver, stem, set).await {
            Ok(set) => sets.push((label, set)),
            Err(messages) => {
                problems.extend(messages.into_iter().map(|message| (message, true)));
                dropped.push(label);
            }
        }
    }
    problems.extend(dropped.into_iter().map(|label| {
        let message = format!("{path}#{label} is not loaded, for its errors above");
        (message, true)
    }));
    (sets, problems)
}

/// The set with its formulas and effects compiled, or why some did not.
async fn compile_set(
    path: &str,
    text: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
    stem: &str,
    set: ParsedSet,
) -> Result<DialogueSet, Vec<String>> {
    let mut errors = Vec::new();
    let mut compile = async |options: Vec<ParsedOption>| {
        let mut compiled = Vec::new();
        for option in options {
            match compile_option(path, text, host, resolver, option).await {
                Ok(option) => compiled.push(option),
                Err(message) => errors.push(message),
            }
        }
        compiled
    };
    let intros = compile(set.intros).await;
    let mut states = Vec::new();
    for state in set.states {
        states.push(DialogueState {
            name: state.name,
            options: compile(state.options).await,
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let remarks = set
        .remarks
        .into_iter()
        .map(|remark| Remark {
            key: remark.key,
            id: remark.id.unwrap_or_default(),
            lines: remark.reply,
            topic: remark.topic,
            note: remark.note,
        })
        .collect();
    Ok(DialogueSet {
        key: format!("{stem}#{}", set.label),
        intros,
        states,
        remarks,
    })
}

async fn compile_option(
    path: &str,
    text: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
    option: ParsedOption,
) -> Result<DialogueOption, String> {
    let located = |source: &Source, err: CompilationError| {
        let location = err.location();
        format_span(
            path,
            text,
            source.offset + location.start(),
            source.offset + location.end(),
            &err,
        )
    };
    let when = match &option.when {
        None => None,
        Some(source) => {
            let module =
                compile_formula(path, &source.text, host, resolver, ExprType::Boolean, &[])
                    .await
                    .map_err(|err| located(source, err))?;
            Some(Formula::in_module(
                Arc::new(module),
                0,
                source.text.as_str(),
            ))
        }
    };
    let effect = match &option.effect {
        None => None,
        Some(source) => Some(Arc::new(
            compile_effect(path, &source.text, host, resolver, &[])
                .await
                .map_err(|err| located(source, err))?,
        )),
    };
    Ok(DialogueOption {
        key: option.key,
        caption: option.caption,
        reply: option.reply,
        when,
        effect,
        next: option.next,
        icon: option.icon,
        topic: option.topic,
        note: option.note,
        id: option.id,
        once: option.once,
        repeat: option.repeat,
        order: option.order,
    })
}

#[cfg(test)]
mod tests {
    use futures_lite::future::block_on;
    use panoply_saga::NoImports;

    use super::*;

    #[test]
    fn a_formula_that_fails_to_compile_drops_its_set_located_in_the_file() {
        let text = "# A {#A}\n\n## @start\n\n> Hi.\n\n```\nwhen: 1 + true\n```\n\n# B {#B}\n\n## @start\n\n> Hi.\n\n# C {#C}\n\nHi.\n";
        let host = HostState::new();
        let mut resolver = NoImports;
        let compiled = compile_sets("dialogue/t.dialogue.md", text, &host, &mut resolver);
        let (sets, problems) = block_on(compiled);
        let labels: Vec<_> = sets.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, ["B"]);
        // The parser's errors, then the compiler's, then the sets they dropped.
        let starts = [
            "dialogue/t.dialogue.md:19:1 A line outside an option",
            "dialogue/t.dialogue.md:8:",
            "dialogue/t.dialogue.md#C is not loaded",
            "dialogue/t.dialogue.md#A is not loaded",
        ];
        assert_eq!(problems.len(), starts.len(), "{problems:?}");
        for ((message, error), start) in problems.iter().zip(starts) {
            assert!(*error && message.starts_with(start), "{start}: {message}");
        }
        assert_eq!(sets[0].1.key, "t.dialogue#B");
    }
}
