//! What a sign, a plaque or a book says. The `Readable` script declares its `read` interaction,
//! whose effect calls `read(self)`.

use bevy::{annotations::DisplayName, prelude::*};
use panoply_exemplar::{
    annotations::{AspectIcon, Multiline},
    InstanceKind, NativeAspect, ReflectAspect,
};
use panoply_game_ui::{OpenReader, ReaderStyle};
use panoply_saga::{ExprType, HostParam, HostState, InvocationContext, VMError};
use serde::{Deserialize, Serialize};

/// What a fixture or wall tile says when read: a phrase, such as an inn's name, set on its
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
        kind == InstanceKind::Fixture || kind == InstanceKind::Wall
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
        let Some(writing) = world.get::<Writing>(self.target) else {
            error!("read: {} has no writing", self.target);
            return;
        };
        OpenReader {
            text: writing.text.clone(),
            style: writing.style,
        }
        .apply(world);
    }
}
