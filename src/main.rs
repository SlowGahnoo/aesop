use std::env;
use std::fs::File;
use std::sync::Arc;
use tracing::{Event, Subscriber};
use tracing_subscriber::fmt::{FormatEvent, FormatFields, FormattedFields};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

use aesop::compiler::codegen::Compiler;
use aesop::compiler::lexer::Lexer;
use aesop::compiler::parser::Parser;
use aesop::compiler::reporter::Reporter;
use aesop::vm::runner::GameRunner;
use aesop::vm::types::*;
use aesop::vm::world::*;

struct CustomEngineFormatter;
impl<S, N> FormatEvent<S, N> for CustomEngineFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &fmt::FmtContext<'_, S, N>,
        mut writer: fmt::format::Writer<'_>,
        event: &Event<'_>,
    ) -> std::fmt::Result {
        let metadata = event.metadata();
        if metadata.target() == "vm_trace" {
            write!(writer, "[{}] ", metadata.level())?;
            ctx.format_fields(writer.by_ref(), event)?;
            return writeln!(writer);
        }
        write!(writer, "[{}] ", metadata.level())?;
        if let Some(scope) = ctx.event_scope() {
            for span in scope.from_root() {
                write!(writer, "{}", span.name())?;
                let fields = span.extensions();
                if let Some(fields_str) = fields.get::<FormattedFields<N>>() {
                    if !fields_str.is_empty() {
                        write!(writer, "{{{}}}", fields_str)?;
                    }
                }
                write!(writer, " -> ")?;
            }
        }
        ctx.format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

fn main() {
    let file = File::create("engine_debug.log").expect("Unable to create log file");
    let file_log_layer = fmt::layer()
        .with_writer(Arc::new(file))
        .with_ansi(false)
        .event_format(CustomEngineFormatter);
    tracing_subscriber::registry()
        .with(EnvFilter::new("debug"))
        .with(file_log_layer)
        .init();
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        // run_game();
    } else {
        match args[1].as_str() {
            "run" => {
                if args.len() < 3 {
                    println!("Usage: {} run <filename>.bin", args[0]);
                    return;
                }
                run_game(&args[2]);
            }
            "compile" => {
                if args.len() < 3 {
                    println!("Usage: {} compile <filename>", args[0]);
                    return;
                }
                compile_game(&args[2]);
            }
            _ => {
                println!("Uknown command. Use 'run' or 'compile'.");
            }
        }
    }
}

fn compile_game(filename: &str) {
    let source = std::fs::read_to_string(filename).expect("File not found");
    let mut reporter = Reporter::new();

    let tokens = {
        let mut lexer = Lexer::new(&source, &mut reporter);
        lexer.tokenize()
    };

    let ast = {
        let mut parser = Parser::new(tokens, &mut reporter);
        parser.parse_program()
    };

    if reporter.has_errors() {
        reporter.print_diagnostics(&source);
        std::process::exit(1);
    }

    let compiler = Compiler::new(ast, &mut reporter);
    match compiler.compile() {
        Ok(game_image) => {
            println!(
                "Success! Compiled {} instructions and {} objects.",
                game_image.bytecode.len(),
                game_image.objects.len()
            );
            let base_name = filename.split('.').next().unwrap_or("story");
            let bin_filename = format!("{}.bin", base_name);
            let encoded_bin: Vec<u8> =
                bincode::serialize(&game_image).expect("Failed to serialize binary image assets");
            if let Err(e) = std::fs::write(&bin_filename, encoded_bin) {
                eprintln!("Failed to write binary image to disk: {}", e);
                std::process::exit(1);
            } else {
                println!("Binary written to '{}", bin_filename);
            }

            let json_filename = format!("{}_debug.json", base_name);
            let encoded_json = serde_json::to_string_pretty(&game_image)
                .expect("Failed to serialize debug JSON representation");
            if let Err(e) = std::fs::write(&json_filename, encoded_json) {
                eprintln!("Failed to write debug JSON file: {}", e);
            } else {
                println!("Debug JSON written to '{}'", json_filename);
            }
        }
        Err(_) => {
            reporter.print_diagnostics(&source);
            std::process::exit(1);
        }
    }
}
fn run_game(filename: &str) {
    let bytes = match std::fs::read(filename) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Error reading file '{}': {}", filename, e);
            std::process::exit(1);
        }
    };
    let mut game_image: GameImage = match bincode::deserialize(&bytes) {
        Ok(img) => img,
        Err(e) => {
            eprintln!("Error deserializing game image: {}", e);
            std::process::exit(1);
        }
    };
    let mut world = WorldState::new(&mut game_image);
    GameRunner::game_loop(&mut world);
}
