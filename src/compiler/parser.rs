use std::panic;

use crate::compiler::ast::*;
use crate::compiler::lexer::Token;
use crate::compiler::reporter::Reporter;
use crate::vm::types::*;

pub struct Parser<'b> {
    tokens: Vec<Spanned<Token>>,
    pos: usize,
    pub reporter: &'b mut Reporter,
}

impl<'b> Parser<'b> {
    pub fn new(tokens: Vec<Spanned<Token>>, reporter: &'b mut Reporter) -> Self {
        Self {
            tokens,
            pos: 0,
            reporter,
        }
    }
    fn cur_token(&self) -> &Token {
        &self.tokens[self.pos].node
    }
    fn cur_span(&self) -> Span {
        self.tokens[self.pos].span
    }

    fn next_token(&mut self) -> &Token {
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        self.cur_token()
    }
    // fn peek_span(&self) -> Span {
    //     if self.pos + 1 < self.tokens.len() {
    //         self.tokens[self.pos + 1].span
    //     } else {
    //         self.cur_span()
    //     }
    // }
    fn peek_token(&self) -> &Token {
        if self.pos + 1 < self.tokens.len() {
            &self.tokens[self.pos + 1].node
        } else {
            &Token::EOF
        }
    }
    /// Advances the parser forward to the next logical statement or definition block
    fn synchronize(&mut self) {
        self.next_token();
        while self.cur_token() != &Token::EOF {
            if matches!(self.peek_token(), Token::Semicolon) {
                self.next_token(); // consume semicolon
                self.next_token(); // prepare parser for the next command
                return;
            }

            // High level definition boundaries as anchors to reset
            match self.cur_token() {
                Token::Object | Token::Room | Token::Function | Token::RBrace => return,
                _ => self.next_token(),
            };
        }
    }
    pub fn parse_program(&mut self) -> Vec<ASTNode> {
        let mut nodes = Vec::new();
        while self.cur_token() != &Token::EOF {
            match self.cur_token() {
                Token::Object => {
                    if let Ok(obj) = self.parse_object_def() {
                        nodes.push(obj);
                    } else {
                        self.synchronize();
                    }
                }
                Token::Room => {
                    if let Ok(room) = self.parse_room_def() {
                        nodes.push(room);
                    } else {
                        self.synchronize();
                    }
                }
                Token::Verb => {
                    if let Ok(verb) = self.parse_verb_declaration() {
                        nodes.push(verb);
                    } else {
                        self.synchronize();
                    }
                }
                Token::Adjective => {
                    if let Ok(adj) = self.parse_adjective_def() {
                        nodes.push(adj);
                    } else {
                        self.synchronize();
                    }
                }
                Token::Function => {
                    if let Ok(func) = self.parse_function_def() {
                        nodes.push(func);
                    } else {
                        self.synchronize();
                    }
                }
                _ => {
                    self.reporter.error(
                        self.cur_span(),
                        format!("Unexpected token at top-level: {:?}", self.cur_token()),
                    );
                    self.synchronize();
                }
            }
        }
        nodes
    }
    fn parse_verb_declaration(&mut self) -> Result<ASTNode, ()> {
        self.expect_token(Token::Verb)?;
        let id = match self.cur_token() {
            Token::Identifier(s) => s.clone(),
            Token::VerbKeyword(action) => {
                self.reporter.error(
                    self.cur_span(),
                    format!(
                        "'{:?}' is a reserved built-in verb and cannot be redeclared.",
                        action
                    ),
                );
                return Err(());
            }
            _ => {
                self.reporter
                    .error(self.cur_span(), "Expected verb identifier".into());
                return Err(());
            }
        };
        self.next_token();
        self.expect_token(Token::LBrace)?;
        let mut infinitive = String::new();
        let mut singular_present = String::new();
        let mut plural_present = String::new();
        let mut forms = Vec::new();

        while *self.cur_token() != Token::RBrace && *self.cur_token() != Token::EOF {
            match self.cur_token() {
                Token::Identifier(field) if field == "infinitive" => {
                    self.next_token();
                    self.expect_token(Token::Equal)?;
                    if let Token::StringLiteral(s) = self.cur_token() {
                        infinitive = s.clone();
                        self.next_token();
                    }
                    self.expect_token(Token::Semicolon)?;
                }
                Token::Identifier(field) if field == "singular" => {
                    self.next_token();
                    self.expect_token(Token::Equal)?;
                    if let Token::StringLiteral(s) = self.cur_token() {
                        singular_present = s.clone();
                        self.next_token();
                    }
                    self.expect_token(Token::Semicolon)?;
                }
                Token::Identifier(field) if field == "plural" => {
                    self.next_token();
                    self.expect_token(Token::Equal)?;
                    if let Token::StringLiteral(s) = self.cur_token() {
                        plural_present = s.clone();
                        self.next_token();
                    }
                    self.expect_token(Token::Semicolon)?;
                }
                Token::Identifier(field) if field == "forms" => {
                    self.next_token();
                    self.expect_token(Token::Equal)?;
                    // Parse the array literal ["str", "str"]
                    self.expect_token(Token::LSquare)?;
                    while *self.cur_token() != Token::RSquare && *self.cur_token() != Token::EOF {
                        if let Token::StringLiteral(s) = self.cur_token() {
                            forms.push(s.clone());
                            self.next_token();
                        } else {
                            self.reporter.error(
                                self.cur_span(),
                                "Expected string literal inside forms list".into(),
                            );
                            return Err(());
                        }
                        if *self.cur_token() == Token::Comma {
                            self.next_token();
                        }
                    }
                    self.expect_token(Token::RSquare)?;
                    self.expect_token(Token::Semicolon)?;
                }
                _ => {
                    self.reporter.error(
                        self.cur_span(),
                        format!(
                            "Expected property declaration, found {:?}",
                            self.cur_token()
                        ),
                    );
                    return Err(());
                }
            }
        }
        self.expect_token(Token::RBrace)?;
        Ok(ASTNode::VerbDecl {
            id,
            infinitive,
            singular_present,
            plural_present,
            forms,
        })
    }
    fn parse_parameters(&mut self) -> Result<Vec<String>, ()> {
        let mut params = Vec::new();
        if matches!(self.cur_token(), Token::LParen) {
            self.next_token();
            if !matches!(self.cur_token(), Token::RParen) {
                loop {
                    if let Token::Identifier(param_name) = self.cur_token() {
                        params.push(param_name.clone());
                        self.next_token();
                    } else {
                        let span = self.cur_span();
                        self.reporter.error(
                            span,
                            "Expected parameter identifier inside parenthesis".into(),
                        );
                        return Err(());
                    }
                    if matches!(self.cur_token(), Token::Comma) {
                        self.next_token();
                    } else {
                        break;
                    }
                }
            }
            if matches!(self.cur_token(), Token::RParen) {
                self.next_token();
            } else {
                let span = self.cur_span();
                self.reporter
                    .error(span, "Expected closing ')' after parameter list".into());
                return Err(());
            }
        }
        Ok(params)
    }
    fn parse_function_def(&mut self) -> Result<ASTNode, ()> {
        self.next_token();
        let id = self.expect_identifier()?;
        let params = self.parse_parameters()?;
        let body = self.parse_block()?;
        Ok(ASTNode::FunctionDef { id, params, body })
    }
    fn parse_trigger_def(&mut self) -> Result<TriggerDef, ()> {
        self.next_token();
        let trigger_name = match self.cur_token() {
            Token::SystemTick => {
                let tok = self.cur_token().clone();
                self.next_token();
                tok
            }
            _ => {
                self.reporter.error(
                    self.cur_span(),
                    "Expected a system trigger name like 'system_tick'".to_string(),
                );
                return Err(());
            }
        };
        self.expect_token(Token::LParen)?;
        self.expect_token(Token::RParen)?;
        let body = self.parse_block()?;
        Ok(TriggerDef { trigger_name, body })
    }
    fn parse_room_def(&mut self) -> Result<ASTNode, ()> {
        self.next_token();
        let id = match &self.cur_token() {
            Token::Identifier(name) => name.to_string(),
            _ => {
                self.reporter.error(
                    self.cur_span(),
                    "Expected identifier after 'room'".to_string(),
                );
                return Err(());
            }
        };
        self.next_token();
        self.expect_token(Token::LBrace)?;
        let mut props = Vec::new();
        let mut verbs = Vec::new();
        let mut triggers = Vec::new();
        while *self.cur_token() != Token::RBrace && *self.cur_token() != Token::EOF {
            let span = self.cur_span();
            match self.cur_token() {
                Token::Verb => match self.parse_verb_def() {
                    Ok(v) => verbs.push(Spanned::new(v, span)),
                    Err(_) => self.synchronize(),
                },
                Token::OnKeyword => match self.parse_trigger_def() {
                    Ok(t) => triggers.push(Spanned::new(t, span)),
                    Err(_) => self.synchronize(),
                },
                _ => match self.parse_property_def() {
                    Ok(p) => props.push(Spanned::new(p, span)),
                    Err(_) => self.synchronize(),
                },
            }
        }
        self.expect_token(Token::RBrace)?;
        Ok(ASTNode::RoomDef {
            id,
            props,
            verbs,
            triggers,
        })
    }
    fn parse_property_def(&mut self) -> Result<PropertyDef, ()> {
        let span = self.cur_span();
        let name = match &self.cur_token() {
            // Get property name
            Token::Identifier(n) => n.clone(),
            // Special case if a single letter is typed for gender
            Token::Gender(_) => "gender".to_string(),
            Token::Name => "name".to_string(),
            _ => {
                self.reporter.error(
                    span,
                    format!("Expected property name but found {:?}", self.cur_token(),),
                );
                return Err(());
            }
        };
        let value = if let Token::Gender(g) = &self.cur_token() {
            let val = Spanned::new(Expr::Gender(*g), span);
            self.next_token();
            val
        } else {
            self.next_token();
            self.expect_token(Token::Equal)?;
            self.parse_expression(0)?
        };
        self.expect_token(Token::Semicolon)?;
        Ok(PropertyDef { name, value })
    }
    fn parse_object_def(&mut self) -> Result<ASTNode, ()> {
        self.next_token();
        let id = if let Token::Identifier(name) = &self.cur_token() {
            name.clone()
        } else {
            self.reporter.error(
                self.cur_span(),
                "Expected identifier after 'object'".to_string(),
            );
            return Err(());
        };
        self.next_token();
        self.expect_token(Token::LBrace)?;
        let mut props = Vec::new();
        let mut verbs = Vec::new();
        let mut triggers = Vec::new();
        while *self.cur_token() != Token::RBrace && *self.cur_token() != Token::EOF {
            let span = self.cur_span();
            match self.cur_token() {
                Token::Verb => match self.parse_verb_def() {
                    Ok(v) => verbs.push(Spanned::new(v, span)),
                    Err(_) => self.synchronize(),
                },
                Token::Identifier(_) | Token::Gender(_) | Token::Name => {
                    match self.parse_property_def() {
                        Ok(p) => props.push(Spanned::new(p, span)),
                        Err(_) => self.synchronize(),
                    }
                }
                Token::OnKeyword => match self.parse_trigger_def() {
                    Ok(t) => triggers.push(Spanned::new(t, span)),
                    Err(_) => self.synchronize(),
                },
                _ => {
                    self.reporter.error(
                        self.cur_span(),
                        format!(
                            "Object {}: Expected property or verb, found {:?}",
                            id,
                            self.cur_token()
                        ),
                    );
                    self.synchronize();
                }
            }
        }
        self.expect_token(Token::RBrace)?;
        Ok(ASTNode::ObjectDef {
            id,
            props,
            verbs,
            triggers,
        })
    }

    fn expect_identifier(&mut self) -> Result<String, ()> {
        if let Token::Identifier(name) = self.cur_token().clone() {
            self.next_token();
            Ok(name)
        } else {
            let span = self.cur_span();
            self.reporter.error(
                span,
                format!(
                    "Syntax Error: Expected an identifier, but found {:?}",
                    self.cur_token(),
                ),
            );
            Err(())
        }
    }
    fn expect_token(&mut self, expected: Token) -> Result<(), ()> {
        if *self.cur_token() == expected {
            self.next_token();
            Ok(())
        } else {
            let span = self.cur_span();
            self.reporter.error(
                span,
                format!(
                    "Syntax Error: Expected token {:?}, but found {:?}",
                    expected,
                    self.cur_token(),
                ),
            );
            Err(())
        }
    }
    fn parse_macro_target(&mut self) -> Result<Spanned<Expr>, ()> {
        // Allow the target to contain dotted property paths natively
        let mut target = self.parse_primary()?;
        loop {
            match self.cur_token() {
                Token::Dot => {
                    self.next_token(); // consume '.'
                    if let Token::Identifier(prop_name) = self.cur_token().clone() {
                        self.next_token(); // consume the property identifier (e.g., "inventory", "location")
                        let target_span = target.span;
                        target = Spanned::new(
                            Expr::Dot {
                                left: Box::new(target),
                                right: prop_name,
                            },
                            target_span,
                        );
                    } else {
                        self.reporter.error(
                    self.cur_span(),
                    format!("Syntax Error: Expected property name identifier after '.', found {:?}", self.cur_token()),
                );
                        return Err(());
                    }
                }
                Token::LSquare => {
                    self.next_token(); // consume '['
                    let index_expr = self.parse_expression(0)?;
                    self.expect_token(Token::RSquare)?;

                    let target_span = target.span;
                    target = Spanned::new(
                        Expr::Index {
                            left: Box::new(target),
                            index: Box::new(index_expr),
                        },
                        target_span,
                    );
                }
                _ => break, // No more dot chains or square bracket index operations
            }
        }
        Ok(target)
    }
    fn parse_primary(&mut self) -> Result<Spanned<Expr>, ()> {
        let span = self.cur_span();
        let token = self.cur_token().clone();
        match token {
            Token::Null => {
                self.next_token();
                Ok(Spanned::new(Expr::Null, span))
            }
            Token::Number(n) => {
                self.next_token();
                Ok(Spanned::new(Expr::Number(n), span))
            }
            Token::StringLiteral(s) => {
                self.next_token();
                Ok(Spanned::new(Expr::String(s), span))
            }
            Token::Identifier(name) => {
                self.next_token();
                if matches!(self.cur_token(), Token::LParen) {
                    self.next_token();
                    let mut args = Vec::new();
                    if !matches!(self.cur_token(), Token::RParen) {
                        loop {
                            args.push(self.parse_expression(0)?);
                            if matches!(self.cur_token(), Token::Comma) {
                                self.next_token();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect_token(Token::RParen)?;
                    Ok(Spanned::new(
                        Expr::Call {
                            function_name: name.to_string(),
                            args,
                        },
                        span,
                    ))
                } else {
                    Ok(Spanned::new(Expr::Identifier(name.to_string()), span))
                }
            }
            Token::Gender(g) => {
                self.next_token();
                Ok(Spanned::new(Expr::Gender(g), span))
            }
            Token::LSquare => {
                if matches!(self.peek_token(), Token::Case(_)) {
                    self.parse_map_expression()
                } else {
                    let list_span = self.cur_span();
                    self.next_token();
                    let mut elements = Vec::new();
                    if !matches!(self.cur_token(), Token::RSquare) {
                        loop {
                            elements.push(self.parse_expression(0)?);
                            if matches!(self.cur_token(), Token::Comma) {
                                self.next_token();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect_token(Token::RSquare)?;
                    Ok(Spanned::new(Expr::List(elements), list_span))
                }
            }
            Token::LParen => {
                self.next_token();
                let expr = self.parse_expression(0)?;
                self.expect_token(Token::RParen)?;
                Ok(expr)
            }
            Token::Case(c) => {
                let case = c;
                self.next_token();
                self.expect_token(Token::Colon)?;
                let target = self.parse_macro_target()?;
                Ok(Spanned::new(
                    Expr::Resolved {
                        case,
                        target: Box::new(target),
                    },
                    span,
                ))
            }
            Token::Name => {
                self.next_token();
                self.expect_token(Token::Colon)?;
                let case = match self.cur_token().clone() {
                    Token::Case(c) => {
                        self.next_token();
                        self.expect_token(Token::Colon)?;
                        c
                    }
                    _ => Case::Nominative,
                };
                let target = self.parse_macro_target()?;
                Ok(Spanned::new(
                    Expr::LinguisticAction {
                        rule: GrammarRule::Case(case),
                        target: Box::new(target),
                    },
                    span,
                ))
            }
            Token::Prep => {
                self.next_token();
                self.expect_token(Token::Colon)?;
                let target = self.parse_macro_target()?;
                Ok(Spanned::new(
                    Expr::LinguisticAction {
                        rule: GrammarRule::Preposition,
                        target: Box::new(target),
                    },
                    span,
                ))
            }
            Token::Art => {
                self.next_token();
                self.expect_token(Token::Colon)?;
                let case = match self.cur_token().clone() {
                    Token::Case(c) => {
                        self.next_token();
                        self.expect_token(Token::Colon)?;
                        c
                    }
                    _ => Case::Nominative,
                };

                let target = self.parse_macro_target()?;
                Ok(Spanned::new(
                    Expr::LinguisticAction {
                        rule: GrammarRule::Article(case),
                        target: Box::new(target),
                    },
                    span,
                ))
            }
            Token::True => {
                self.next_token();
                Ok(Spanned::new(Expr::Bool(true), span))
            }
            Token::False => {
                self.next_token();
                Ok(Spanned::new(Expr::Bool(false), span))
            }
            _ => {
                self.reporter.error(
                    span,
                    format!("Unexpected token in expression: {:?}", self.cur_token()),
                );
                Err(())
            }
        }
    }
    fn parse_map_expression(&mut self) -> Result<Spanned<Expr>, ()> {
        let span = self.cur_span();
        self.expect_token(Token::LSquare)?;
        let mut entries = Vec::new();
        while *self.cur_token() != Token::RSquare {
            let case = if let Token::Case(c) = *self.cur_token() {
                c
            } else {
                self.reporter.error(
                    self.cur_span(),
                    "Expected Case (nom, acc, gen, voc) in map setup".to_string(),
                );
                return Err(());
            };
            self.next_token();
            self.expect_token(Token::Colon)?;
            if let Token::StringLiteral(s) = &self.cur_token() {
                entries.push((case.clone(), s.to_string()));
                self.next_token();
            } else {
                panic!(
                    "Expected string after case colon but found {:?}",
                    self.cur_token()
                );
            }
            if *self.cur_token() == Token::Comma {
                self.next_token();
            }
        }
        self.expect_token(Token::RSquare)?;
        Ok(Spanned::new(Expr::Map(entries), span))
    }
    fn parse_adjective_def(&mut self) -> Result<ASTNode, ()> {
        self.next_token();
        let id = match &self.cur_token() {
            Token::Identifier(name) => name.to_string(),
            _ => {
                self.reporter
                    .error(self.cur_span(), "Expected adjective identifier".to_string());
                return Err(());
            }
        };
        self.next_token();
        self.expect_token(Token::LBrace)?;
        let mut stem = String::new();
        let mut pattern = AdjectivePattern::OsIO;
        while *self.cur_token() != Token::RBrace && *self.cur_token() != Token::EOF {
            match self.cur_token() {
                Token::Identifier(field) if field == "stem" => {
                    self.next_token();
                    self.expect_token(Token::Equal)?;
                    if let Token::StringLiteral(s) = self.cur_token() {
                        stem = s.to_string();
                    }
                    self.next_token();
                    self.expect_token(Token::Semicolon)?;
                }
                Token::Identifier(field) if field == "pattern" => {
                    self.next_token();
                    self.expect_token(Token::Equal)?;
                    if let Token::PatternKeyword(p) = self.cur_token() {
                        pattern = *p;
                    } else if let Token::Number(val) = self.cur_token() {
                        pattern =
                            AdjectivePattern::from_repr(*val).unwrap_or(AdjectivePattern::OsIO);
                    }
                    self.next_token();
                    self.expect_token(Token::Semicolon)?;
                }
                _ => {
                    self.reporter.error(
                        self.cur_span(),
                        format!("Invalid adjective definition field: {:?}", self.cur_token()),
                    );
                    return Err(());
                }
            }
        }
        self.expect_token(Token::RBrace)?;
        Ok(ASTNode::AdjectiveDef { id, stem, pattern })
    }
    fn parse_verb_def(&mut self) -> Result<VerbDef, ()> {
        self.next_token();
        let verb_name = match self.cur_token() {
            Token::Identifier(name) => {
                let n = name.clone();
                self.next_token();
                n
            }
            Token::VerbKeyword(action) => {
                let name = format!("{:?}", action).to_lowercase();
                self.next_token();
                name
            }
            _ => {
                self.reporter.error(
                    self.cur_span(),
                    format!(
                        "Expected verb identifier or built-in action keyword, found {:?}",
                        self.cur_token()
                    ),
                );
                return Err(());
            }
        };
        let params = self.parse_parameters()?;
        let body = self.parse_block()?;
        Ok(VerbDef {
            verb_name,
            params,
            body,
        })
    }
    fn parse_block(&mut self) -> Result<Vec<Spanned<Statement>>, ()> {
        self.expect_token(Token::LBrace)?;
        let mut stats = Vec::new();
        while *self.cur_token() != Token::RBrace && *self.cur_token() != Token::EOF {
            let span = self.cur_span();
            match self.parse_statement() {
                Ok(stmt) => stats.push(Spanned::new(stmt, span)),
                Err(_) => self.synchronize(),
            }
        }
        self.expect_token(Token::RBrace)?;
        Ok(stats)
    }
    fn parse_match_statement(&mut self) -> Result<Statement, ()> {
        self.next_token();
        let expr = self.parse_expression(0)?;
        self.expect_token(Token::LBrace)?;
        let mut arms = Vec::new();
        while !matches!(self.cur_token(), Token::RBrace) {
            let mut arm_patterns = Vec::new();
            arm_patterns.push(self.parse_expression(0)?);
            while matches!(self.cur_token(), Token::Pipe) {
                self.next_token();
                arm_patterns.push(self.parse_expression(0)?);
            }
            self.expect_token(Token::FatArrow)?;
            let body = self.parse_block()?;
            arms.push(MatchArm {
                patterns: arm_patterns,
                body,
            });
            if matches!(self.cur_token(), Token::Comma) {
                self.next_token();
            }
        }
        self.expect_token(Token::RBrace)?;
        Ok(Statement::Match { expr, arms })
    }

    fn parse_while_statement(&mut self) -> Result<Statement, ()> {
        self.next_token();
        let condition = self.parse_expression(0)?;
        self.expect_token(Token::LBrace)?;
        let mut body = Vec::new();
        while !matches!(self.cur_token(), Token::RBrace | Token::EOF) {
            body.push(Spanned::new(self.parse_statement()?, self.cur_span()));
        }
        self.expect_token(Token::RBrace)?;
        Ok(Statement::While { condition, body })
    }

    fn parse_for_in_statement(&mut self) -> Result<Statement, ()> {
        self.next_token();
        let iterator_name = if let Token::Identifier(name) = self.cur_token().clone() {
            self.next_token();
            name
        } else {
            self.reporter.error(
                self.cur_span(),
                "Expected iterator variable name after 'for'".into(),
            );
            return Err(());
        };
        self.expect_token(Token::In)?;
        let list_expr = self.parse_expression(0)?;
        self.expect_token(Token::LBrace)?;
        let mut body = Vec::new();
        while !matches!(self.cur_token(), Token::RBrace | Token::EOF) {
            body.push(Spanned::new(self.parse_statement()?, self.cur_span()));
        }
        self.expect_token(Token::RBrace)?;
        Ok(Statement::ForIn {
            iterator_name,
            list_expr,
            body,
        })
    }

    fn parse_statement(&mut self) -> Result<Statement, ()> {
        match &self.cur_token().clone() {
            Token::Print => {
                self.next_token();

                // Check if a TemplateSeparator exists before we hit a Semicolon or EOF
                let mut is_template = false;
                let mut lookahead = 0;
                while self.pos + lookahead < self.tokens.len() {
                    let tok = &self.tokens[self.pos + lookahead].node;
                    if matches!(tok, Token::TemplateSeparator) {
                        is_template = true;
                        break;
                    }
                    if matches!(tok, Token::Semicolon | Token::EOF) {
                        break;
                    }
                    lookahead += 1;
                }

                if !is_template {
                    let expr = self.parse_expression(0)?;
                    self.expect_token(Token::Semicolon)?;
                    return Ok(Statement::Print(expr));
                }

                let mut raw_segments = Vec::new();
                while !matches!(self.cur_token(), Token::Semicolon | Token::EOF) {
                    let span = self.cur_span();
                    match self.cur_token() {
                        Token::StringLiteral(text) => {
                            raw_segments.push(Spanned::new(Expr::String(text.clone()), span));
                            self.next_token();
                        }
                        Token::TemplateSeparator => {
                            self.next_token();

                            // Handle empty braces `{ }` safely
                            if matches!(self.cur_token(), Token::TemplateSeparator) {
                                self.next_token();
                                continue;
                            }
                            raw_segments.push(self.parse_expression(0)?);

                            self.expect_token(Token::TemplateSeparator)?;
                        }
                        t => {
                            self.reporter.error(
                                self.cur_span(),
                                format!("Unexpected token inside string template block: {:?}", t),
                            );
                            return Err(());
                        }
                    }
                }
                self.expect_token(Token::Semicolon)?;
                let segments: Vec<Spanned<Expr>> = raw_segments
                    .into_iter()
                    .filter(|expr| !matches!(&expr.node, Expr::String(s) if s.is_empty()))
                    .collect();
                Ok(Statement::PrintTemplate(segments))
            }
            Token::If => {
                self.next_token();
                let cond = self.parse_expression(0)?;
                let then_branch = self.parse_block()?;
                let mut else_branch = None;
                if matches!(self.cur_token(), Token::Else) {
                    self.next_token();
                    if matches!(self.cur_token(), Token::If) {
                        let nested_if = Spanned::new(self.parse_statement()?, self.cur_span());
                        else_branch = Some(vec![nested_if]);
                    } else {
                        else_branch = Some(self.parse_block()?);
                    }
                }
                Ok(Statement::If {
                    condition: cond,
                    then_branch,
                    else_branch,
                })
            }
            Token::While => self.parse_while_statement(),
            Token::For => self.parse_for_in_statement(),
            Token::Match => self.parse_match_statement(),
            Token::Return => {
                self.next_token();
                // Return value
                let expr = if *self.cur_token() != Token::Semicolon {
                    Some(self.parse_expression(0)?)
                } else {
                    None
                };

                self.expect_token(Token::Semicolon)?;
                Ok(Statement::Return(expr))
            }
            Token::Local => {
                self.next_token();
                if let Token::Identifier(name) = self.cur_token().clone() {
                    self.next_token();
                    self.expect_token(Token::Equal)?;
                    let value = self.parse_expression(0)?;
                    self.expect_token(Token::Semicolon)?;
                    Ok(Statement::LocalDecl { name, value })
                } else {
                    self.reporter.error(self.cur_span(), format!("Syntax Error: Expected valid identifier following local declaration keyword, found {:?}", self.cur_token()));
                    Err(())
                }
            }
            _ => {
                // 1. Parse the left-hand side as a general expression first
                let lhs = self.parse_expression(0)?;

                // 2. Check if this is an assignment statement
                if *self.cur_token() == Token::Equal {
                    self.next_token();

                    let val = self.parse_expression(0)?;
                    self.expect_token(Token::Semicolon)?;

                    // 3. Inspect the structure of the left-hand side expression
                    match lhs.node {
                        // Case A: Standard variable assignment (e.g., score = 10;)
                        Expr::Identifier(name) => Ok(Statement::Assign {
                            target: name,
                            value: val,
                        }),
                        // Case B: Dot notation property assignment (e.g., self.location = player;)
                        Expr::Dot { left, right } => {
                            Ok(Statement::AssignProperty {
                                object: *left, // Unbox the Spanned<Expr>
                                property: right,
                                value: val,
                            })
                        }
                        // Case C: Invalid target (e.g., 10 = player;)
                        _ => {
                            self.reporter.error(
                                lhs.span,
                                "Syntax Error: Invalid assignment target. Expected a variable or property access.".to_string(),
                            );
                            Err(())
                        }
                    }
                } else {
                    // 4. No '=' found, so it's a standalone expression statement (e.g., foo();)
                    self.expect_token(Token::Semicolon)?;
                    Ok(Statement::ExprStmt(lhs))
                }
            }
        }
    }
    pub fn get_precedence(token: &Token) -> i32 {
        match token {
            Token::DoubleEqual
            | Token::BangEqual
            | Token::Greater
            | Token::Less
            | Token::GreaterEqual
            | Token::LessEqual => 10,
            Token::Plus | Token::Minus => 20,
            Token::Star | Token::Slash => 30,
            Token::Dot | Token::LSquare => 40,
            _ => 0,
        }
    }
    fn parse_unary(&mut self) -> Result<Spanned<Expr>, ()> {
        let span = self.cur_span();
        match self.cur_token() {
            Token::Minus | Token::Bang => {
                let op = self.cur_token().clone();
                self.next_token();
                let expr = self.parse_unary()?;
                Ok(Spanned::new(
                    Expr::Unary {
                        op,
                        expr: Box::new(expr),
                    },
                    span,
                ))
            }
            _ => self.parse_primary(),
        }
    }
    pub fn parse_expression(&mut self, precedence: i32) -> Result<Spanned<Expr>, ()> {
        let mut left = self.parse_unary()?;
        let left_span = left.span;
        while precedence < Self::get_precedence(&self.cur_token()) {
            let op = self.cur_token().clone();
            self.next_token();
            if matches!(op, Token::Dot) {
                if let Token::Identifier(prop_name) = self.cur_token().clone() {
                    self.next_token();
                    left = Spanned::new(
                        Expr::Dot {
                            left: Box::new(left),
                            right: prop_name,
                        },
                        left_span,
                    )
                } else {
                    self.reporter.error(
                        self.cur_span(),
                        format!(
                            "Syntax Error: Expected property name identifier after '.', found {:?}",
                            self.cur_token()
                        ),
                    );
                    return Err(());
                }
            } else if matches!(op, Token::LSquare) {
                let index_expr = self.parse_expression(0)?;
                self.expect_token(Token::RSquare)?;
                left = Spanned::new(
                    Expr::Index {
                        left: Box::new(left),
                        index: Box::new(index_expr),
                    },
                    left_span,
                )
            } else {
                let right = self.parse_expression(Self::get_precedence(&op))?;
                left = Spanned::new(
                    Expr::Binary {
                        left: Box::new(left),
                        op,
                        right: Box::new(right),
                    },
                    left_span,
                );
            }
        }
        Ok(left)
    }
}

impl Statement {
    pub fn desugar(self, span: Span) -> Vec<Spanned<Statement>> {
        match self {
            Statement::ForIn {
                iterator_name,
                list_expr,
                body,
            } => {
                let mut desugared_stmts = Vec::new();
                let hidden_list = "$list".to_string();
                let hidden_idx = "$idx".to_string();
                let hidden_len = "$len".to_string();
                // local $list = <list_expr>;
                desugared_stmts.push(Spanned::new(
                    Statement::LocalDecl {
                        name: hidden_list.clone(),
                        value: list_expr,
                    },
                    span,
                ));
                // local $len = len($list);
                let len_expr = Spanned::new(
                    Expr::Call {
                        function_name: "len".to_string(),
                        args: vec![Spanned::new(Expr::Identifier(hidden_list.clone()), span)],
                    },
                    span,
                );
                desugared_stmts.push(Spanned::new(
                    Statement::LocalDecl {
                        name: hidden_len.clone(),
                        value: len_expr,
                    },
                    span,
                ));
                // local $idx = 0;
                desugared_stmts.push(Spanned::new(
                    Statement::LocalDecl {
                        name: hidden_idx.clone(),
                        value: Spanned::new(Expr::Number(0), span),
                    },
                    span,
                ));
                desugared_stmts.push(Spanned::new(
                    Statement::LocalDecl {
                        name: iterator_name.clone(),
                        value: Spanned::new(Expr::Number(0), span),
                    },
                    span,
                ));
                let condition = Spanned::new(
                    Expr::Binary {
                        left: Box::new(Spanned::new(Expr::Identifier(hidden_idx.clone()), span)),
                        op: Token::Less,
                        right: Box::new(Spanned::new(Expr::Identifier(hidden_len.clone()), span)),
                    },
                    span,
                );

                // Construct the inner while loop body
                let mut while_body = Vec::new();
                // let <iterator_name> = $list[$idx];
                let index_expr = Spanned::new(
                    Expr::Index {
                        left: Box::new(Spanned::new(Expr::Identifier(hidden_list.clone()), span)),
                        index: Box::new(Spanned::new(Expr::Identifier(hidden_idx.clone()), span)),
                    },
                    span,
                );
                while_body.push(Spanned::new(
                    Statement::Assign {
                        target: iterator_name.clone(),
                        value: index_expr,
                    },
                    span,
                ));
                // Append the user's actual loop body statements
                for stmt in body {
                    let loc_span = stmt.span;
                    while_body.extend(stmt.node.desugar(loc_span));
                }

                // $idx = $idx + 1;
                let increment_expr = Spanned::new(
                    Expr::Binary {
                        left: Box::new(Spanned::new(Expr::Identifier(hidden_idx.clone()), span)),
                        op: Token::Plus,
                        right: Box::new(Spanned::new(Expr::Number(1), span)),
                    },
                    span,
                );
                while_body.push(Spanned::new(
                    Statement::Assign {
                        target: hidden_idx.clone(),
                        value: increment_expr,
                    },
                    span,
                ));
                // Assemble the final While statement
                desugared_stmts.push(Spanned::new(
                    Statement::While {
                        condition,
                        body: while_body,
                    },
                    span,
                ));
                desugared_stmts
            }
            // Return all other statements unmodified
            other => vec![Spanned::new(other, span)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::lexer::Lexer;

    fn make_test_parser<'a>(input: &'a str, reporter: &'a mut Reporter) -> Parser<'a> {
        let tokens = Lexer::new(input, reporter).tokenize();
        Parser::new(tokens, reporter)
    }

    #[test]
    fn test_parse_unary_minus_and_booleans() {
        let input = "print -10;";
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::Print(expr) = stmt {
            assert!(matches!(
                expr.node,
                Expr::Unary {
                    op: Token::Minus,
                    ..
                }
            ));
        } else {
            panic!("Expected Statement::Print");
        }

        let input_bool = "print !true;";
        let mut parser_bool = make_test_parser(input_bool, &mut reporter);
        let stmt_bool = parser_bool.parse_statement().unwrap();

        if let Statement::Print(expr) = stmt_bool {
            if let Expr::Unary {
                op: Token::Bang,
                expr: sub_expr,
            } = expr.node
            {
                assert!(matches!(sub_expr.node, Expr::Bool(true)));
            } else {
                panic!("Expected Unary structural representation");
            }
        }
    }

    #[test]
    fn test_parse_basic_print_template() {
        let input = r#"print "Score: {score}\n";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        match stmt {
            Statement::PrintTemplate(segments) => {
                let has_score_text = segments
                    .iter()
                    .any(|s| matches!(s.node, Expr::String(ref text) if text.contains("Score:")));
                let has_id = segments
                    .iter()
                    .any(|s| matches!(s.node, Expr::Identifier(ref id) if id == "score"));

                assert!(
                    has_score_text,
                    "Expected a string segment containing 'Score:'"
                );
                assert!(has_id, "Expected identifier segment 'score'");
            }
            other => panic!("Expected Statement::PrintTemplate, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_complex_template_expressions() {
        let input = r#"print "Result: {a + b * 2} | {get_score()}";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        match stmt {
            Statement::PrintTemplate(segments) => {
                assert_eq!(segments.len(), 4);
                assert!(matches!(segments[0].node, Expr::String(_)));
                assert!(matches!(segments[1].node, Expr::Binary { .. }));
                assert!(matches!(segments[2].node, Expr::String(_)));
                assert!(matches!(segments[3].node, Expr::Call { .. }));
            }
            other => panic!("Expected PrintTemplate, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_preposition_macro() {
        let input = r#"print "Go {prep: self}.";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        match stmt {
            Statement::PrintTemplate(segments) => {
                let has_prep = segments.iter().any(|s| {
                    matches!(
                        s.node,
                        Expr::LinguisticAction {
                            rule: GrammarRule::Preposition,
                            ..
                        }
                    )
                });
                assert!(
                    has_prep,
                    "Expected a Preposition LinguisticAction inside template segments"
                );
            }
            other => panic!("Expected PrintTemplate, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_template_with_no_expressions() {
        let input = r#"print "Just a normal string";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        assert!(matches!(stmt, Statement::Print(_)));
    }

    #[test]
    fn test_parse_template_empty_braces() {
        let input = r#"print "{ }";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let _ = parser.parse_statement().unwrap();
    }

    #[test]
    fn test_parse_nested_macro_and_math() {
        let input = r#"print "Name: {name:Nom: self}, HP: {hp + 10}!";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::PrintTemplate(segments) = stmt {
            let has_macro = segments
                .iter()
                .any(|s| matches!(s.node, Expr::LinguisticAction { .. }));
            let has_binary = segments
                .iter()
                .any(|s| matches!(s.node, Expr::Binary { .. }));

            assert!(has_macro, "Expected a LinguisticAction macro segment");
            assert!(has_binary, "Expected a Binary math expression segment");
        } else {
            panic!("Expected PrintTemplate");
        }
    }

    #[test]
    fn test_parse_multiple_macros_back_to_back() {
        let input = r#"print "{name:Nom: self} {art:Nom: self}";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::PrintTemplate(segments) = stmt {
            assert_eq!(segments.len(), 3);
            assert!(matches!(segments[0].node, Expr::LinguisticAction { .. }));
            assert!(matches!(segments[1].node, Expr::String(ref s) if s == " "));
            assert!(matches!(segments[2].node, Expr::LinguisticAction { .. }));
        } else {
            panic!("Expected PrintTemplate");
        }
    }

    #[test]
    fn test_parse_macro_with_function_target() {
        let input = r#"print "Target: {name:Nom: get_target()}";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::PrintTemplate(segments) = stmt {
            if let Expr::LinguisticAction { target, .. } = &segments[1].node {
                assert!(matches!(target.node, Expr::Call { .. }));
            } else {
                panic!("Expected LinguisticAction");
            }
        }
    }

    #[test]
    fn test_parse_object_definition() {
        let input = "object sword { name = \"Sword\"; }";
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let ast = parser.parse_program();

        assert_eq!(ast.len(), 1);
        if let ASTNode::ObjectDef { id, props, .. } = &ast[0] {
            assert_eq!(id, "sword");
            assert_eq!(props.len(), 1);
            assert_eq!(props[0].node.name, "name");
            assert!(matches!(props[0].node.value.node, Expr::String(ref s) if s == "Sword"));
        } else {
            panic!("Expected ASTNode::ObjectDef");
        }
    }

    #[test]
    fn test_binary_expression_precedence() {
        let input = "print 1 + 2 * 3;";
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::Print(expr) = stmt {
            if let Expr::Binary {
                op: Token::Plus,
                ref right,
                ..
            } = expr.node
            {
                assert!(matches!(
                    right.node,
                    Expr::Binary {
                        op: Token::Star,
                        ..
                    }
                ));
            } else {
                panic!("Precedence failed: did not parse as 1 + (2 * 3)");
            }
        } else {
            panic!("Expected Statement::Print");
        }
    }

    #[test]
    fn test_parse_missing_semicolon_error() {
        let input = "object sword { name = \"Sword\" }";
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        parser.parse_program();
        assert!(
            parser.reporter.has_errors(),
            "Expected parser to log syntax error for missing semicolon"
        );
    }
    #[test]
    fn test_parse_macro_with_dot_notation_target() {
        let input = r#"print "Test {name:acc:self.location}";"#;
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::PrintTemplate(segments) = stmt {
            // segments[0] is the literal string "Test "
            // segments[1] should be our LinguisticAction macro segment
            assert!(
                segments.len() >= 2,
                "Expected at least two template segments"
            );

            match &segments[1].node {
                Expr::LinguisticAction { rule, target } => {
                    // 1. Verify the macro grammar rules were parsed cleanly
                    assert!(
                        matches!(rule, GrammarRule::Case(Case::Accusative)),
                        "Expected Accusative grammar rule case"
                    );

                    // 2. CRITICAL: Verify that the dot notation is contained INSIDE the macro target
                    if let Expr::Dot { left, right } = &target.node {
                        assert!(
                            matches!(left.node, Expr::Identifier(ref id) if id == "self"),
                            "Expected dot notation left side to be 'self'"
                        );
                        assert_eq!(
                            right, "location",
                            "Expected dot notation right side to be 'location'"
                        );
                    } else {
                        panic!(
                            "Bug Regressed! Macro target is not an Expr::Dot. Found: {:?}",
                            target.node
                        );
                    }
                }
                other => panic!(
                    "Expected segment to be a LinguisticAction expression, found {:?}",
                    other
                ),
            }
        } else {
            panic!("Expected statement to be parsed as a Statement::PrintTemplate");
        }
    }
    #[test]
    fn test_parse_list_literal() {
        let input = "print [1, 2, 3, 4];";
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::Print(expr) = stmt {
            if let Expr::List(elements) = expr.node {
                assert_eq!(elements.len(), 4);
                assert!(matches!(elements[0].node, Expr::Number(1)));
                assert!(matches!(elements[3].node, Expr::Number(4)));
            } else {
                panic!("Expected Expr::List, found {:?}", expr.node);
            }
        } else {
            panic!("Expected Statement::Print, found {:?}", stmt);
        }
    }
    #[test]
    fn test_parse_list_indexing() {
        let input = "print my_list[2];";
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::Print(expr) = stmt {
            if let Expr::Index { left, index } = expr.node {
                assert!(matches!(left.node, Expr::Identifier(ref id) if id == "my_list"));
                assert!(matches!(index.node, Expr::Number(2)));
            } else {
                panic!("Expected Expr::Index, found {:?}", expr.node);
            }
        } else {
            panic!("Expected Statement::Print, found {:?}", stmt);
        }
    }
    #[test]
    fn test_parse_dot_and_index_precedence() {
        let input = "print self.inventory[0];";
        let mut reporter = Reporter::new();
        let mut parser = make_test_parser(input, &mut reporter);
        let stmt = parser.parse_statement().unwrap();

        if let Statement::Print(expr) = stmt {
            // The outer expression must be the Indexing operation because it binds left-to-right
            if let Expr::Index { left, index } = expr.node {
                assert!(matches!(index.node, Expr::Number(0)));

                // The inner expression (the list provider) must be the Dot notation lookup
                if let Expr::Dot {
                    left: obj,
                    right: prop,
                } = left.node
                {
                    assert!(matches!(obj.node, Expr::Identifier(ref id) if id == "self"));
                    assert_eq!(prop, "inventory");
                } else {
                    panic!(
                        "Expected inner expression to be Expr::Dot, found {:?}",
                        left.node
                    );
                }
            } else {
                panic!(
                    "Expected outer expression to be Expr::Index, found {:?}",
                    expr.node
                );
            }
        } else {
            panic!("Expected Statement::Print");
        }
    }
}
