use aesop::vm::parser::*;
use aesop::vm::types::*;
use aesop::vm::actions::*;
use std::collections::HashSet;

mod common;

#[test]
fn test_greek_parser_dictionary_building() {
    let mut env = common::TestEnv::new();
    let world = env.world();

    let mut parser = CommandParser::new();
    parser.build_dictionary(&world);

    assert!(parser.noun_dict.contains_key("κλειδι"));

    let raw_candidates = parser.noun_dict.get("κλειδι").unwrap();
    let unique_candidates: HashSet<&ObjectId> = raw_candidates.iter().collect();

    assert_eq!(unique_candidates.len(), 2);
    assert!(unique_candidates.contains(&common::KEY_A_ID));
    assert!(unique_candidates.contains(&common::KEY_B_ID));
}

#[test]
fn test_greek_parser_normalization_and_resolution() {
    let mut env = common::TestEnv::new();
    let world = env.world();

    let mut parser = CommandParser::new();
    parser.build_dictionary(&world);

    let input_variants = vec![
        "παρε το κλειδι",
        "πάρε το κλειδί",
        "ΠΑΡΕ ΤΟ ΚΛΕΙΔΙ",
    ];

    for input in input_variants {
        let ast_nodes = parser.parse_to_ast(input);
        assert_eq!(ast_nodes.len(), 1, "Parser failed to produce exactly one root command node");

        let cmd = parser.resolve_command(ast_nodes[0].clone(), &world);
        assert_eq!(cmd.verb, ActionType::Take);
        assert_eq!(cmd.targets.len(), 1);
        
        match &cmd.targets[0] {
            Target::Ambiguous(candidates) => {
                assert_eq!(candidates.len(), 2);
                assert!(candidates.contains(&common::KEY_A_ID));
                assert!(candidates.contains(&common::KEY_B_ID));
            }
            _ => panic!("Expected target to resolve into an Ambiguous cluster layer"),
        }
    }
}

#[test]
fn test_coordinate_noun_phrase_list_chaining() {
    let mut env = common::TestEnv::new();
    let world = env.world();

    let mut parser = CommandParser::new();
    parser.build_dictionary(&world);

    let input = "παρε το κλειδι και το σπαθι";
    let ast_nodes = parser.parse_to_ast(input);
    
    assert_eq!(ast_nodes.len(), 1);
    
    match &ast_nodes[0] {
        ASTNode::Command { verb, direct_objects, .. } => {
            assert_eq!(*verb, ActionType::Take);
            assert_eq!(direct_objects.len(), 2);
        }
        _ => panic!("Expected compound input to parse down into a single ASTNode::Command structure"),
    }
}

#[test]
fn test_parser_filler_word_isolation() {
    let mut env = common::TestEnv::new();
    let world = env.world();

    let mut parser = CommandParser::new();
    parser.build_dictionary(&world);

    let basic_ast = parser.parse_to_ast("παρε κλειδι");
    let messy_ast = parser.parse_to_ast("ρε συ παρε την την το κλειδι λοιπον");

    assert_eq!(basic_ast.len(), messy_ast.len(), "Lexer noise words caused a syntax drop");
    
    let cmd_basic = parser.resolve_command(basic_ast[0].clone(), &world);
    let cmd_messy = parser.resolve_command(messy_ast[0].clone(), &world);

    assert_eq!(cmd_basic.verb, cmd_messy.verb);
    assert_eq!(cmd_basic.targets, cmd_messy.targets);
}
