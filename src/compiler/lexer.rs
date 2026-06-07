use std::collections::VecDeque;

use crate::{
    compiler::ast::{Span, Spanned},
    compiler::reporter::*,
    vm::actions::*,
    vm::types::*,
};

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Token {
    Object,
    Room,
    Adjective,
    If,
    Else,
    Return,
    Gender(Gender),
    Case(Case),

    Identifier(String),
    StringLiteral(String),
    Number(i32),
    Null,

    LBrace,
    RBrace,
    LParen,
    RParen,
    LSquare,
    RSquare,
    Semicolon,
    Comma,
    Pipe,
    Dot,
    Equal,
    Colon,
    Plus,
    Minus,
    Star,
    Slash,
    DoubleEqual,
    Bang,
    BangEqual,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
    Arrow,
    FatArrow,
    VerbKeyword(ActionType),
    PatternKeyword(AdjectivePattern),
    OnKeyword,
    SystemTick,
    Name,
    Prep,
    Art,
    Function,
    Print,
    Verb,
    Local,
    TemplateSeparator,
    While,
    For,
    In,
    Match,
    True,
    False,
    EOF,
}

pub struct Lexer<'a, 'b> {
    source: std::str::Chars<'a>,
    line: usize,
    col: usize,
    buffer: VecDeque<Spanned<Token>>,
    pub reporter: &'b mut Reporter,
}

impl<'a, 'b> Lexer<'a, 'b> {
    pub fn new(source: &'a str, reporter: &'b mut Reporter) -> Self {
        Self {
            source: source.chars(),
            line: 1,
            col: 1,
            buffer: VecDeque::new(),
            reporter,
        }
    }
    fn peek_char(&self) -> Option<char> {
        self.source.clone().next()
    }

    fn next_char(&mut self) -> Option<char> {
        if let Some(c) = self.source.next() {
            if c == '\n' {
                self.line += 1;
                self.col = 1
            } else {
                self.col += 1;
            }
            Some(c)
        } else {
            None
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek_char() {
            if c.is_whitespace() {
                self.next_char();
            } else if c == '/' {
                let mut cloned = self.source.clone();
                cloned.next();
                if cloned.next() == Some('/') {
                    self.next_char();
                    self.next_char();
                    self.skip_comment();
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }
    pub fn tokenize(&mut self) -> Vec<Spanned<Token>> {
        let mut tokens = Vec::new();
        while let Some(tok) = self.next_spanned_token() {
            let is_eof = matches!(tok.node, Token::EOF);
            tokens.push(tok);
            if is_eof {
                break;
            }
        }
        tokens
    }

    pub fn next_spanned_token(&mut self) -> Option<Spanned<Token>> {
        if let Some(tok) = self.buffer.pop_front() {
            return Some(tok);
        }
        self.skip_whitespace();
        let span = Span {
            line: self.line,
            col: self.col,
        };
        let ch = match self.next_char() {
            Some(c) => c,
            None => return Some(Spanned::new(Token::EOF, span)),
        };
        let token = match ch {
            '{' => Token::LBrace,
            '}' => Token::RBrace,
            '(' => Token::LParen,
            ')' => Token::RParen,
            '[' => Token::LSquare,
            ']' => Token::RSquare,
            ':' => Token::Colon,
            ';' => Token::Semicolon,
            '.' => Token::Dot,
            ',' => Token::Comma,
            '|' => Token::Pipe,
            '=' => {
                if self.peek_char() == Some('=') {
                    self.next_char();
                    Token::DoubleEqual
                } else if self.peek_char() == Some('>') {
                    self.next_char();
                    Token::FatArrow
                } else {
                    Token::Equal
                }
            }
            '!' => {
                if self.peek_char() == Some('=') {
                    self.next_char();
                    Token::BangEqual
                } else {
                    Token::Bang
                }
            }
            '/' => Token::Slash,
            '+' => Token::Plus,
            '*' => Token::Star,
            '-' => {
                if self.peek_char() == Some('>') {
                    self.next_char();
                    Token::Arrow
                } else {
                    Token::Minus
                }
            }
            '>' => {
                if self.peek_char() == Some('=') {
                    self.next_char();
                    Token::GreaterEqual
                } else {
                    Token::Greater
                }
            }
            '<' => {
                if self.peek_char() == Some('=') {
                    self.next_char();
                    Token::LessEqual
                } else {
                    Token::Less
                }
            }
            '"' => self.handle_string_template(),
            '0'..='9' => self.read_number(ch),
            _ if ch.is_alphabetic() || ch == '_' => self.read_identifier(ch),
            unknown => {
                self.reporter.error(
                    span,
                    format!("Lexer Error: Unexpected character '{}'", unknown),
                );
                return self.next_spanned_token();
            }
        };
        Some(Spanned::new(token, span))
    }
    fn read_identifier(&mut self, first_char: char) -> Token {
        let mut identifier = String::new();
        identifier.push(first_char);
        while let Some(c) = self.peek_char() {
            if c.is_alphanumeric() || c == '_' {
                identifier.push(self.next_char().unwrap());
            } else {
                break;
            }
        }
        match identifier.as_str() {
            "function" | "συναρτηση" => Token::Function,
            "print" | "εκτυπωσε" => Token::Print,
            "verb" | "ρημα" => Token::Verb,
            "object" | "αντικειμενο" => Token::Object,
            "room" | "δωματιο" => Token::Room,
            "adj" | "επιθετο" => Token::Adjective,
            "if" | "αν" => Token::If,
            "else" | "αλλιως" => Token::Else,
            "return" | "επιστρεψε" => Token::Return,

            "take" | "παρε" => Token::VerbKeyword(ActionType::Take),
            "open" | "ανοιξε" => Token::VerbKeyword(ActionType::Open),
            "drop" | "αφησε" => Token::VerbKeyword(ActionType::Drop),
            "put" => Token::VerbKeyword(ActionType::Put),
            "unlock" => Token::VerbKeyword(ActionType::Unlock),
            "go" => Token::VerbKeyword(ActionType::Go),
            "talk" => Token::VerbKeyword(ActionType::Talk),

            "prep" | "προθ" => Token::Prep,
            "art" | "αρθ" => Token::Art,
            "name" | "ονομα" => Token::Name,
            "local" => Token::Local,
            "match" => Token::Match,
            "null" => Token::Null,
            "on" => Token::OnKeyword,
            "system_tick" => Token::SystemTick,

            "os_i_o" => Token::PatternKeyword(AdjectivePattern::OsIO),
            "os_a_o" => Token::PatternKeyword(AdjectivePattern::OsAO),
            "υς_ια_υ" => Token::PatternKeyword(AdjectivePattern::YsIaY),
            "ης_ης_ες" => Token::PatternKeyword(AdjectivePattern::IsIsEs),
            "ιος_ια_ιο" => Token::PatternKeyword(AdjectivePattern::IosIaIo),

            "masculine" | "m" | "αρσενικο" => Token::Gender(Gender::Masculine),
            "feminine" | "f" | "θυλικο" => Token::Gender(Gender::Feminine),
            "neuter" | "n" | "ουδετερο" => Token::Gender(Gender::Neuter),

            "nom" | "Nom" | "ον" => Token::Case(Case::Nominative),
            "acc" | "Acc" | "αιτ" => Token::Case(Case::Accusative),
            "gen" | "Gen" | "γεν" => Token::Case(Case::Genitive),
            "voc" | "Voc" | "κλ" => Token::Case(Case::Vocative),
            "while" | "οσο" => Token::While,
            "for" => Token::For,
            "in" => Token::In,
            "true" => Token::True,
            "false" => Token::False,
            _ => Token::Identifier(identifier),
        }
    }

    fn handle_string_template(&mut self) -> Token {
        let mut current_fragment = String::new();
        // A temporary storage vector to collect tokens sequentially
        let mut local_collected_tokens = Vec::new();

        let mut fragment_start_span = Span {
            line: self.line,
            col: self.col,
        };

        while let Some(c) = self.next_char() {
            match c {
                '"' => {
                    // Reached the closing quote!
                    // 1. If there's any remaining string text, push it to our sequence first
                    if !current_fragment.is_empty() {
                        local_collected_tokens.push(Spanned {
                            node: Token::StringLiteral(current_fragment),
                            span: fragment_start_span,
                        });
                    }

                    // 2. If the entire string was completely empty, return an empty literal
                    if local_collected_tokens.is_empty() {
                        return Token::StringLiteral("".to_string());
                    }

                    // 3. Extract the first token to return immediately (maintains strict left-to-right order)
                    let first_token = local_collected_tokens.remove(0);

                    // 4. Push all subsequent pieces into the lookahead buffer in order
                    for token in local_collected_tokens {
                        self.buffer.push_back(token);
                    }

                    return first_token.node;
                }

                '\\' => {
                    if let Some(escaped_char) = self.next_char() {
                        match escaped_char {
                            'n' => current_fragment.push('\n'),
                            't' => current_fragment.push('\t'),
                            'r' => current_fragment.push('\r'),
                            '"' => current_fragment.push('"'),
                            '\\' => current_fragment.push('\\'),
                            unknown => {
                                current_fragment.push('\\');
                                current_fragment.push(unknown);
                            }
                        }
                    } else {
                        self.reporter.error(
                            fragment_start_span,
                            "Lexer Error: String literal ends with a dangling escape backslash '\\'".to_string()
                        );
                        return Token::StringLiteral(current_fragment);
                    }
                }

                '{' => {
                    if !current_fragment.is_empty() {
                        local_collected_tokens.push(Spanned {
                            node: Token::StringLiteral(current_fragment.clone()),
                            span: fragment_start_span,
                        });
                        current_fragment.clear();
                    }

                    let brace_span = Span {
                        line: self.line,
                        col: self.col - 1,
                    };
                    local_collected_tokens.push(Spanned {
                        node: Token::TemplateSeparator,
                        span: brace_span,
                    });

                    let mut inner_expr_str = String::new();
                    let inner_start_span = Span {
                        line: self.line,
                        col: self.col,
                    };

                    while let Some(inner_c) = self.peek_char() {
                        if inner_c == '}' || inner_c == '"' || inner_c == '\n' {
                            break;
                        }
                        inner_expr_str.push(self.next_char().unwrap());
                    }

                    let mut sub_lexer = Lexer::new(&inner_expr_str, self.reporter);
                    sub_lexer.line = inner_start_span.line;
                    sub_lexer.col = inner_start_span.col;

                    let mut inner_tokens = sub_lexer.tokenize();
                    if let Some(last) = inner_tokens.last() {
                        if last.node == Token::EOF {
                            inner_tokens.pop();
                        }
                    }

                    // Push sub-tokens into local collection instead of the global buffer
                    for spanned_token in inner_tokens {
                        local_collected_tokens.push(spanned_token);
                    }

                    if self.peek_char() == Some('}') {
                        self.next_char();
                        let closing_brace_span = Span {
                            line: self.line,
                            col: self.col - 1,
                        };
                        local_collected_tokens.push(Spanned {
                            node: Token::TemplateSeparator,
                            span: closing_brace_span,
                        });
                    } else {
                        self.reporter.error(
                            inner_start_span,
                            "Lexer Error: Unclosed template expression chunk missing matching '}'"
                                .to_string(),
                        );
                        local_collected_tokens.push(Spanned {
                            node: Token::TemplateSeparator,
                            span: Span {
                                line: self.line,
                                col: self.col,
                            },
                        });
                    }

                    fragment_start_span = Span {
                        line: self.line,
                        col: self.col,
                    };
                }

                _ => {
                    current_fragment.push(c);
                }
            }
        }

        self.reporter.error(
            fragment_start_span,
            "Lexer Error: Unterminated string literal reached End-Of-File without a closing quote"
                .to_string(),
        );

        // Maintain consistent left-to-right order even on error flushing
        if !current_fragment.is_empty() {
            local_collected_tokens.push(Spanned {
                node: Token::StringLiteral(current_fragment),
                span: fragment_start_span,
            });
        }

        if local_collected_tokens.is_empty() {
            return Token::StringLiteral("".to_string());
        }

        let first_token = local_collected_tokens.remove(0);
        for token in local_collected_tokens {
            self.buffer.push_back(token);
        }
        first_token.node
    }
    fn read_number(&mut self, first_digit: char) -> Token {
        let mut number_str = String::new();
        number_str.push(first_digit);
        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() {
                // not using is_numeric because we want strictly digits
                number_str.push_str(&self.next_char().unwrap().to_string());
            } else {
                break;
            }
        }
        let val = number_str.parse::<i32>().unwrap_or(0);
        Token::Number(val)
    }
    fn skip_comment(&mut self) {
        while let Some(ch) = self.next_char() {
            if matches!(ch, '\n' | '\r') {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lexer_span_tracking() {
        // Test that multiline input correctly tracks line numbers
        let input = "object\n  room";
        let mut reporter = Reporter::new();
        let tokens = Lexer::new(input, &mut reporter).tokenize();

        assert_eq!(tokens[0].node, Token::Object);
        assert_eq!(tokens[0].span.line, 1);

        assert_eq!(tokens[1].node, Token::Room);
        assert_eq!(tokens[1].span.line, 2);
        assert_eq!(tokens[1].span.col, 3);
    }

    #[test]
    fn test_lexer_string_template_nesting() {
        // Ensures complex templates with nested braces parse correctly
        let input = r#"print "{a + {b}}";"#;
        let mut reporter = Reporter::new();
        let tokens = Lexer::new(input, &mut reporter).tokenize();

        // Verify we hit the separators
        let separators: Vec<_> = tokens
            .iter()
            .filter(|t| t.node == Token::TemplateSeparator)
            .collect();
        assert_eq!(separators.len(), 2);
    }
}
