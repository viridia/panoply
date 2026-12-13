//! A document as an asset: a `*.doc.md` file in `assets/documents/`, its text read by the reader's
//! subset ([`crate::writing`]). A file with labels holds an entry for each, a labeled asset named
//! `file#Label`; the file itself is the whole text.

use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
};

use crate::writing::{parse, Block, LineBreaks, Parsed};

/// A document's text, or one entry's, in the blocks the reader letters.
#[derive(Asset, TypePath, Debug)]
pub struct Document {
    pub blocks: Vec<Block>,
}

/// Reads `*.doc.md` files.
#[derive(Default, TypePath)]
pub(crate) struct DocumentLoader;

impl AssetLoader for DocumentLoader {
    type Asset = Document;
    type Error = BevyError;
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
        let parsed = read(&text);
        for message in problems(&path, &text, &parsed) {
            warn!("{message}");
        }
        for (label, blocks) in parsed.entries() {
            load_context.add_labeled_asset(label.to_string(), Document { blocks });
        }
        Ok(Document {
            blocks: parsed.all(),
        })
    }

    fn extensions(&self) -> &[&str] {
        &["doc.md"]
    }
}

fn read(text: &str) -> Parsed {
    parse(text, LineBreaks::Joined)
}

/// What the subset does not read in `text`, the file at `path`, each located as `path:line:column`.
fn problems(path: &str, text: &str, parsed: &Parsed) -> Vec<String> {
    parsed
        .problems
        .iter()
        .map(|problem| {
            let before = &text[..problem.offset];
            let line = before.matches('\n').count() + 1;
            let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
            format!("{path}:{line}:{column} {}", problem.message)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn the_documents_read_without_problems() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/documents");
        let mut read_any = false;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if !path.to_string_lossy().ends_with(".doc.md") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let messages = problems(&path.to_string_lossy(), &text, &read(&text));
            assert!(messages.is_empty(), "{}", messages.join("\n"));
            read_any = true;
        }
        assert!(read_any, "assets/documents/ holds no document");
    }

    #[test]
    fn a_problem_is_located_by_line_and_column() {
        let text = "# A\n\n  **B**\n";
        let messages = problems("t.doc.md", text, &read(text));
        assert_eq!(messages.len(), 1);
        assert!(messages[0].starts_with("t.doc.md:3:3 "), "{}", messages[0]);
    }
}
