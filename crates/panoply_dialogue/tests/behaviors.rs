//! Every module in `assets/behaviors/` compiles against the goal types, disabling none of its
//! packages. Here, not in `panoply_goals`, since `Conversation` is this crate's goal.

use bevy::prelude::*;
use panoply_saga::{
    compile_module, format_error, natives::add_natives, ExprType, HostState, NoImports, ScriptVm,
    StackValue, VMError,
};

/// `player`, as the actors' plugin registers it, reading no world.
fn read_player(_vm: &mut ScriptVm) -> Result<StackValue, VMError> {
    Ok(StackValue::Entity(Entity::PLACEHOLDER))
}

#[test]
fn the_behavior_modules_compile() {
    let mut host = HostState::new();
    add_natives(&mut host);
    panoply_goals::add_goals(&mut host);
    host.add_goal::<panoply_dialogue::Conversation>("Conversation");
    host.add_goal::<panoply_dialogue::Speak>("Speak");
    panoply_actors::add_talk(&mut host);
    host.add_global_prop("player", read_player, ExprType::Entity);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/behaviors");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        let name = format!("behaviors/{}", path.file_name().unwrap().to_string_lossy());
        let module = futures_lite::future::block_on(compile_module(&name, &src, &host, &NoImports))
            .unwrap_or_else(|err| panic!("{}", format_error(&name, &src, &err)));
        assert!(
            module.disabled_aspects().is_empty(),
            "{name}: {:?}",
            module.disabled_aspects()
        );
        assert!(module
            .aspects()
            .iter()
            .all(|aspect| !aspect.goals.is_empty()));
    }
}
