use crate::vm::actions::*;
use crate::vm::parser::CommandParser;
use crate::vm::types::*;
use crate::vm::vm::{ExecutionStatus, VM};
use crate::vm::world::WorldState;
use std::io::Write;
use tracing::{error, info_span};

pub struct GameRunner;

impl GameRunner {
    pub fn game_loop(world: &mut WorldState) {
        let mut registry = ActionRegistry::new();
        for (verb_id, compiled_verb) in &world.image.verbs {
            registry.register(*verb_id, compiled_verb.grammar.clone());
        }
        let mut parser = CommandParser::new();
        let mut vm = VM::new(world, registry);
        vm.persona = Persona::Plural;
        // Run the startup script
        let _ = vm.run();
        vm.action_look_around();
        print!("{}", vm.output_buffer);
        vm.output_buffer.clear();
        // let mut parser = CommandParser::new();
        parser.build_dictionary(vm.world);

        loop {
            print!("\n> ");
            if std::io::stdout().flush().is_err() {
                break;
            }

            let mut input = String::new();
            if std::io::stdin().read_line(&mut input).is_err() {
                println!("Σφάλμα κατά την ανάγνωση της εισόδου.");
                break;
            }

            let trimmed = input.trim();

            // If the player just hits enter, skip processing
            if trimmed.is_empty() {
                continue;
            }

            if trimmed == "έξοδος" || trimmed == "quit" {
                break;
            }
            // System hooks
            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
            match tokens[0].to_lowercase().as_str() {
                "save" | "αποθήκευση" | "αποθηκευση" => {
                    let filename = if tokens.len() > 1 {
                        format!("{}.json", tokens[1])
                    } else {
                        "savegame.json".to_string()
                    };

                    match vm.save_game(&filename) {
                        Ok(()) => {
                            vm.output_buffer.push_str(&format!(
                                "Το παιχνίδι αποθηκεύτηκε επιτυχώς στο αρχείο '{}'!\n",
                                filename
                            ));
                        }
                        Err(e) => {
                            vm.output_buffer
                                .push_str(&format!("Σφάλμα κατά την αποθήκευση: {}\n", e));
                        }
                    }
                    print!("{}", vm.output_buffer);
                    vm.output_buffer.clear();
                    continue; // Skip standard process_turn parsing
                }
                "load" | "φόρτωση" | "φορτωση" => {
                    let filename = if tokens.len() > 1 {
                        format!("{}.json", tokens[1])
                    } else {
                        "savegame.json".to_string()
                    };

                    if !std::path::Path::new(&filename).exists() {
                        println!(
                            "Σφάλμα: Δεν βρέθηκε αποθηκευμένο παιχνίδι με όνομα '{}'.",
                            filename
                        );
                        continue;
                    }

                    match vm.load_game(&filename) {
                        Ok(()) => {
                            vm.output_buffer.push_str(&format!(
                                "Το παιχνίδι φορτώθηκε επιτυχώς από το αρχείο '{}'!\n",
                                filename
                            ));
                            print!("{}", vm.output_buffer);
                            vm.output_buffer.clear();

                            // Re-run look around so the player immediately remembers where they are
                            vm.action_look_around();
                            print!("{}", vm.output_buffer);
                            vm.output_buffer.clear();
                        }
                        Err(e) => {
                            println!("Σφάλμα κατά τη φόρτωση: {}", e);
                        }
                    }
                    continue; // Skip standard process_turn parsing
                }
                _ => {} // Not a system command, fall through to process_turn
            }
            Self::process_turn(&mut parser, &input, &mut vm);
        }
    }
    pub fn process_turn(parser: &mut CommandParser, input: &str, vm: &mut VM) {
        let turn_span = info_span!("player_turn", command_input = %input.trim());
        let _enter = turn_span.enter();
        let ast_nodes = parser.parse_to_ast(&input);
        for ast in ast_nodes {
            let mut command = parser.resolve_command(ast, vm.world);
            loop {
                match vm.execute_command(&command) {
                    Ok(ExecutionStatus::Success) => {
                        print!("{}", vm.output_buffer);
                        vm.output_buffer.clear();
                        if let Err(e) = vm.tick_npcs() {
                            error!(?e, "VM Failed executing background NPC routines");
                            vm.print_runtime_crash_dump(e);
                            std::process::exit(1);
                        }
                        if !vm.output_buffer.is_empty() {
                            print!("{}", vm.output_buffer);
                            vm.output_buffer.clear();
                        }
                        break;
                    }
                    Ok(ExecutionStatus::SuspendedForAmbiguity { candidates }) => {
                        print!("{}", vm.output_buffer);
                        vm.output_buffer.clear();
                        std::io::stdout().flush().unwrap();
                        let mut choice = String::new();
                        std::io::stdin()
                            .read_line(&mut choice)
                            .expect("Αποτυχία ανάγνωσης");
                        choice = choice.trim().to_string();
                        if let Ok(n) = choice.parse::<usize>() {
                            if n > 0 && n <= candidates.len() {
                                command.targets = vec![Target::Single(candidates[n - 1])];
                                continue;
                            }
                        }
                        println!("Μη έγκυρη επιλογή. Η ενέργεια ακυρώθηκε.");
                        break;
                    }
                    Err(error) => {
                        error!(?error, "Virtual Machine crashed during execution loop");
                        print!("{}", vm.output_buffer);
                        vm.print_runtime_crash_dump(error);
                        std::process::exit(1);
                    }
                }
            }
        }
    }
}
