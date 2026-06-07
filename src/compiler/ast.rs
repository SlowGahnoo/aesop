use crate::compiler::lexer::Token;
use crate::vm::types::*;

#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

#[derive(Debug)]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

impl<T> Spanned<T> {
    pub fn new(node: T, span: Span) -> Self {
        Self { node, span }
    }
}

#[derive(Debug, PartialEq)]
pub enum GrammarRule {
    Case(Case),
    Preposition,
    Article(Case),
}

#[derive(Debug)]
pub struct TriggerDef {
    pub trigger_name: Token,
    pub body: Vec<Spanned<Statement>>,
}

#[derive(Debug)]
pub enum ASTNode {
    ObjectDef {
        id: String,
        props: Vec<Spanned<PropertyDef>>,
        verbs: Vec<Spanned<VerbDef>>,
        triggers: Vec<Spanned<TriggerDef>>
    },
    RoomDef {
        id: String,
        props: Vec<Spanned<PropertyDef>>,
        verbs: Vec<Spanned<VerbDef>>,
        triggers: Vec<Spanned<TriggerDef>>
    },
    VerbDecl {
        id: String,
        infinitive: String,
        singular_present: String,
        plural_present: String,
        forms: Vec<String>,
    },
    AdjectiveDef {
        id: String,
        stem: String,
        pattern: AdjectivePattern,
    },
    FunctionDef {
        id: String,
        params: Vec<String>,
        body: Vec<Spanned<Statement>>,
    },
}

#[derive(Debug)]
pub struct VerbDef {
    pub verb_name: String,
    pub params: Vec<String>,
    pub body: Vec<Spanned<Statement>>,
}

#[derive(Debug)]
pub struct PropertyDef {
    pub name: String,
    pub value: Spanned<Expr>,
}

#[derive(Debug)]
pub enum Expr {
    Null,
    Number(i32),
    String(String),
    Identifier(String),
    Bool(bool),
    Unary {
        op: Token,
        expr: Box<Spanned<Expr>>,
    },
    Binary {
        left: Box<Spanned<Expr>>,
        op: Token,
        right: Box<Spanned<Expr>>,
    },
    Gender(Gender),
    Map(Vec<(Case, String)>),
    Resolved {
        case: Case,
        target: Box<Spanned<Expr>>,
    },
    LinguisticAction {
        rule: GrammarRule,
        target: Box<Spanned<Expr>>,
    },
    Call {
        function_name: String,
        args: Vec<Spanned<Expr>>,
    },
    Dot {
        left: Box<Spanned<Expr>>,
        right: String,
    },
    List(Vec<Spanned<Expr>>),
    Index {
        left: Box<Spanned<Expr>>,
        index: Box<Spanned<Expr>>,
    },
}

#[derive(Debug)]
pub struct MatchArm {
    pub patterns: Vec<Spanned<Expr>>,
    pub body: Vec<Spanned<Statement>>,
}

#[derive(Debug)]
pub enum Statement {
    Print(Spanned<Expr>),
    PrintTemplate(Vec<Spanned<Expr>>),
    LocalDecl {
        name: String,
        value: Spanned<Expr>,
    },
    Assign {
        target: String,
        value: Spanned<Expr>,
    },
    AssignProperty {
        object: Spanned<Expr>,
        property: String,
        value: Spanned<Expr>,
    },
    If {
        condition: Spanned<Expr>,
        then_branch: Vec<Spanned<Statement>>,
        else_branch: Option<Vec<Spanned<Statement>>>,
    },
    While {
        condition: Spanned<Expr>,
        body: Vec<Spanned<Statement>>,
    },
    ForIn {
        iterator_name: String,
        list_expr: Spanned<Expr>,
        body: Vec<Spanned<Statement>>,
    },
    Match {
        expr: Spanned<Expr>,
        arms: Vec<MatchArm>,
    },
    Return(Option<Spanned<Expr>>),
    ExprStmt(Spanned<Expr>),
}
