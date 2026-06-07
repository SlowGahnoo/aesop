use crate::compiler::ast::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
    pub severity: Severity,
}

pub struct Reporter {
    pub diagnostics: Vec<Diagnostic>,
}

impl Reporter {
    pub fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
        }
    }
    pub fn report(&mut self, span: Span, message: String, severity: Severity) {
        self.diagnostics.push(Diagnostic {
            span,
            message,
            severity,
        });
    }
    pub fn error(&mut self, span: Span, message: String) {
        self.report(span, message, Severity::Error);
    }
    pub fn warning(&mut self, span: Span, message: String) {
        self.report(span, message, Severity::Warning);
    }
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| matches!(d.severity, Severity::Error))
    }
    /// Prints out diagnostic errors cleanly for the terminal user
    pub fn print_diagnostics(&self, source_code: &str) {
        let lines: Vec<&str> = source_code.lines().collect();
        for diag in &self.diagnostics {
            let label = match diag.severity {
                Severity::Error => "\x1b[31m[Error]\x1b[0m",
                Severity::Warning => "\x1b[33m[Warning]\x1b[0m",
            };

            println!(
                "{} at line {}, col {}: {}",
                label, diag.span.line, diag.span.col, diag.message
            );

            // Contextual source printing
            if diag.span.line > 0 && diag.span.line <= lines.len() {
                println!("  | ");
                println!("{:3} | {}", diag.span.line, lines[diag.span.line - 1]);
                println!("  | {}^", " ".repeat(diag.span.col.saturating_sub(1)));
            }
            println!();
        }
    }
}
