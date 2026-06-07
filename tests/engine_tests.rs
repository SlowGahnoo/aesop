use aesop::vm::types::*;
use aesop::vm::actions::*;
use aesop::vm::vm::{ExecutionStatus, VM};

mod common;

#[test]
fn test_runtime_ambiguity_menu_suspension() {
    let mut env = common::TestEnv::new();
    let mut world = env.world();

    let cmd = Command {
        verb: ActionType::Take,
        targets: vec![Target::Ambiguous(vec![common::KEY_A_ID, common::KEY_B_ID])],
        prep_role: PrepRole::None,
        prep_target: Target::None,
    };

    let mut vm = VM::new(&mut world, ActionRegistry::new());
    let result = vm.execute_command(&cmd).unwrap();

    match result {
        ExecutionStatus::SuspendedForAmbiguity { candidates } => {
            assert_eq!(candidates.len(), 2);
            assert!(vm.output_buffer.contains("Ποιό από όλα εννοείς;"));
        }
        _ => panic!("Expected execution state loop to yield Suspension status!"),
    }
}
