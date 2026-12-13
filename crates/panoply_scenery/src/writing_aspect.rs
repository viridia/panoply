//! What a sign, a plaque or a book says. The `Readable` script declares its `read` interaction,
//! whose effect calls `read(self)`.

use bevy::{annotations::DisplayName, prelude::*};
use panoply_exemplar::{
    annotations::{AspectIcon, Multiline},
    DocumentFile, InstanceKind, NativeAspect, ReflectAspect,
};
use panoply_game_ui::{OpenReader, ReaderStyle, ReaderText};
use panoply_items::ItemType;
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};
use serde::{Deserialize, Serialize};

/// What a fixture, wall tile or carried item says when read: a phrase, such as an inn's name, set on its
/// exemplar or overridden per instance. Native, since the reader reads it (D105).
#[derive(Component, Debug, Reflect, Clone, Serialize, Deserialize)]
#[reflect(Aspect, Component, Default, Serialize, Deserialize)]
#[reflect(@AspectIcon("editor/icons/lucide/scroll-text.png"))]
#[serde(default)]
pub struct Writing {
    /// The phrase, which may break lines, as a name over a trade.
    /// In the subset of Markdown a sign uses: `#` its title, then paragraphs.
    #[reflect(@DisplayName("Text"), @Multiline)]
    pub text: String,
    /// A document, or an entry of one as `file#Label`, shown in place of the text. Left out of a
    /// file when empty.
    #[reflect(@DisplayName("Document"))]
    #[serde(skip_serializing_if = "DocumentFile::is_empty")]
    pub document: DocumentFile,
    /// The face it is lettered on in the reader. Left out of a file when `sign`, so writings saved
    /// before it had a style save unchanged.
    #[serde(skip_serializing_if = "is_sign")]
    pub style: ReaderStyle,
}

impl Default for Writing {
    /// A placeholder that says it is one, so a sign left blank reads as unfinished, not broken.
    fn default() -> Self {
        Self {
            text: "The author forgot to write anything here.".into(),
            document: DocumentFile::default(),
            style: ReaderStyle::default(),
        }
    }
}

fn is_sign(style: &ReaderStyle) -> bool {
    *style == ReaderStyle::Sign
}

impl NativeAspect for Writing {
    type Config = Self;

    fn config(&self) -> Self {
        self.clone()
    }

    fn can_attach(&self, kind: InstanceKind) -> bool {
        matches!(
            kind,
            InstanceKind::Fixture | InstanceKind::Wall | InstanceKind::Item
        )
    }
}

/// Adds `read(target)` to the host, for effects to call.
pub fn add_read_command(host: &mut HostState) {
    host.add_command(
        "read",
        read,
        vec![HostParam {
            name: "target".into(),
            ty: ExprType::Entity,
        }],
    );
}

/// `read(target)`, an effect's host command.
fn read(ctx: &mut InvocationContext) -> Result<(), VMError> {
    let target: Entity = ctx.arg()?;
    ctx.queue(ReadWriting { target })
}

/// Opens the reader on the target's [`Writing`].
#[derive(Debug, Clone, Copy)]
pub struct ReadWriting {
    pub target: Entity,
}

impl Command for ReadWriting {
    type Out = ();

    fn apply(self, world: &mut World) {
        // A carried note's writing is its definition's (D174).
        let writing = world.get::<Writing>(self.target).or_else(|| {
            let ItemType(definition) = world.get::<ItemType>(self.target)?;
            world.get::<Writing>(*definition)
        });
        let Some(writing) = writing else {
            error!("read: {} has no writing", self.target);
            return;
        };
        let style = writing.style;
        let text = if writing.document.is_empty() {
            ReaderText::Phrase(writing.text.clone())
        } else {
            let path = writing.document.path().to_string();
            ReaderText::Document(world.resource::<AssetServer>().load(path))
        };
        OpenReader { text, style }.apply(world);
    }
}
