//! What a sign, a plaque or a book says. The `Readable` script declares its `read` interaction,
//! whose effect calls `read(self)`.

use bevy::{annotations::DisplayName, prelude::*};
use panoply_exemplar::{
    annotations::{AspectIcon, Multiline},
    InstanceKind, NativeAspect, ReflectAspect,
};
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
    #[reflect(@DisplayName("Text"), @Multiline)]
    pub text: String,
}

impl Default for Writing {
    /// A placeholder that says it is one, so a sign left blank reads as unfinished, not broken.
    fn default() -> Self {
        Self {
            text: "The author forgot to write anything here.".into(),
        }
    }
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

/// Shows the target's [`Writing`]. TODO(PAN78d): opens the reader; until then it is logged.
#[derive(Debug, Clone, Copy)]
pub struct ReadWriting {
    pub target: Entity,
}

impl Command for ReadWriting {
    type Out = ();

    fn apply(self, world: &mut World) {
        match world.get::<Writing>(self.target) {
            Some(writing) => info!("read {}: {:?}", self.target, writing.text),
            None => error!("read: {} has no writing", self.target),
        }
    }
}
