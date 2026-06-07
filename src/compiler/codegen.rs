use crate::compiler::ast::*;
use crate::compiler::lexer::Token;
use crate::compiler::reporter::Reporter;
use crate::vm::types::*;
use crate::vm::actions::*;
use crate::vm::opcodes::*;
use crate::vm::vm::*;

use std::collections::HashMap;
use std::usize;

#[derive(Debug, Clone)]
pub enum SymbolValue {
    Object(ObjectId),
    Room(ObjectId),
    Adjective(AdjectiveId),
    Property(Property),
    LocalVar(u32), // Index on the VM stack
    GlobalVar(u32),
    Function(u32),
    BuiltInVerb(ActionType),
    CustomVerb(VerbId)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineKind {
    Function,
    Verb,
    SystemHook,
}

#[derive(Debug)]
pub struct SymbolTable {
    pub scopes: Vec<HashMap<String, SymbolValue>>,
    pub next_obj_id: u32,
    pub next_verb_id: u32,
    pub next_adj_id: u32,
    pub next_global_slot: u32,
    pub next_local_slot: u32,
}

impl SymbolTable {
    pub fn new() -> Self {
        let mut global_scope = HashMap::new();
        global_scope.insert("player".to_string(), SymbolValue::Object(PLAYER_ID));
        global_scope.insert("self".to_string(), SymbolValue::Object(PLAYER_ID));
        global_scope.insert("SYSTEM_GLOBALS".to_string(), SymbolValue::Object(SYSTEM_ID));

        global_scope.insert("score".to_string(), SymbolValue::Property(Property::Score));
        global_scope.insert("turns".to_string(), SymbolValue::Property(Property::Turns));

        global_scope.insert("look".to_string(), SymbolValue::BuiltInVerb(ActionType::Look));
        global_scope.insert("take".to_string(), SymbolValue::BuiltInVerb(ActionType::Take));
        global_scope.insert("open".to_string(), SymbolValue::BuiltInVerb(ActionType::Open));
        global_scope.insert("drop".to_string(), SymbolValue::BuiltInVerb(ActionType::Drop));
        global_scope.insert("put".to_string(), SymbolValue::BuiltInVerb(ActionType::Put));
        global_scope.insert("unlock".to_string(), SymbolValue::BuiltInVerb(ActionType::Unlock));
        global_scope.insert("talk".to_string(), SymbolValue::BuiltInVerb(ActionType::Talk));

        for &prop_str in Property::all_strings() {
            if let Ok(prop_enum) = prop_str.parse::<Property>() {
                global_scope.insert(prop_str.to_string(), SymbolValue::Property(prop_enum));
            }
        }
        Self {
            scopes: vec![global_scope],
            next_obj_id: 100, // Arbitrarily start user objects at 100
            next_verb_id: 100,
            next_adj_id: 0,
            next_global_slot: 0,
            next_local_slot: 0
        }
    }

    pub fn enter_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }
    pub fn exit_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }
    pub fn lookup(&self, name: &str) -> Option<&SymbolValue> {
        for scope in self.scopes.iter().rev() {
            if let Some(val) = scope.get(name) {
                return Some(val)
            }
        }
        None
    }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut SymbolValue> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(val) = scope.get_mut(name) {
                return Some(val)
            }
        }
        None
    }
    pub fn insert_global(&mut self, name: String, value: SymbolValue) {
        self.scopes[0].insert(name, value);
    }
    pub fn insert(&mut self, name: String, value: SymbolValue) {
        if let Some(current_scope) = self.scopes.last_mut() {
            current_scope.insert(name, value);
        }
    }

    // pub fn remove(&mut self, name: &str) {
    //     self.symbols.remove(name);
    // }
    //
    // pub fn contains(&self, name: &str) -> bool {
    //     self.symbols.contains_key(name)
    // }
    pub fn allocate_object_id(&mut self) -> ObjectId {
        let id = ObjectId(self.next_obj_id);
        self.next_obj_id += 1;
        id
    }
    pub fn allocate_verb_id(&mut self) -> VerbId {
        let id = VerbId(self.next_verb_id);
        self.next_verb_id += 1;
        id
    }
    pub fn allocate_adjective_id(&mut self) -> AdjectiveId {
        let id = AdjectiveId(self.next_adj_id);
        self.next_adj_id += 1;
        id
    }
}

pub struct Compiler<'b> {
    ast: Vec<ASTNode>,
    pub symbols: SymbolTable,
    pub bytecode: Vec<OpCode>,
    pub string_table: Vec<String>,
    pub initial_objects: HashMap<ObjectId, GameObject>,
    pub compiled_adjectives: HashMap<AdjectiveId, Adjective>,
    pub compiled_verbs: HashMap<VerbId, CompiledVerb>,
    init_fixup_idx: Option<usize>,
    pub current_routine: Option<RoutineKind>,
    pub reporter: &'b mut Reporter,
}

impl<'b> Compiler<'b> {
    pub fn new(ast: Vec<ASTNode>, reporter: &'b mut Reporter) -> Self {
        Self {
            ast,
            symbols: SymbolTable::new(),
            bytecode: Vec::new(),
            string_table: Vec::new(),
            initial_objects: HashMap::new(),
            compiled_verbs: HashMap::new(),
            compiled_adjectives: HashMap::new(),
            init_fixup_idx: None,
            current_routine: None,
            reporter,
        }
    }
    fn get_string_index(&mut self, s: String) -> u32 {
        if let Some(index) = self.string_table.iter().position(|x| *x == s) {
            index as u32
        } else {
            self.string_table.push(s);
            (self.string_table.len() - 1) as u32
        }
    }

    pub fn run_discovery_pass(&mut self) {
        for node in self.ast.iter() {
            match node {
                ASTNode::ObjectDef { id, .. } => {
                    let obj_id = self.symbols.allocate_object_id();
                    self.symbols
                        .insert(id.to_string(), SymbolValue::Object(obj_id));
                }
                ASTNode::RoomDef { id, .. } => {
                    let room_id = self.symbols.allocate_object_id();
                    self.symbols
                        .insert(id.to_string(), SymbolValue::Room(room_id));
                }
                ASTNode::VerbDecl { id, .. } => {
                    let verb_id = self.symbols.allocate_verb_id();
                    self.symbols.insert(id.to_string(), SymbolValue::CustomVerb(verb_id));
                }
                ASTNode::AdjectiveDef { id, .. } => {
                    let adj_id = self.symbols.allocate_adjective_id();
                    self.symbols
                        .insert(id.to_string(), SymbolValue::Adjective(adj_id));
                }
                ASTNode::FunctionDef { id, .. } => {
                    self.symbols
                        .insert(id.to_string(), SymbolValue::Function(0));
                }
            }
        }
    }
    pub fn run_generation_pass(&mut self) {
        let mut player = GameObject::new(PLAYER_ID, Gender::Masculine);
        player.names.insert(
            Case::Nominative,
            StringId(self.get_string_index("παίκτης".to_string())),
        );
        player.names.insert(
            Case::Accusative,
            StringId(self.get_string_index("παίκτη".to_string())),
        );
        self.initial_objects.insert(PLAYER_ID, player);

        let globals_obj = GameObject::new(SYSTEM_ID, Gender::Neuter);
        self.initial_objects.insert(SYSTEM_ID, globals_obj);
        let nodes = std::mem::take(&mut self.ast);
        for node in nodes {
            match node {
                ASTNode::ObjectDef { id, props, verbs , triggers} | ASTNode::RoomDef { id, props, verbs , triggers} => {
                    let obj_id = match self.symbols.lookup(&id).unwrap() {
                        SymbolValue::Object(uid) | SymbolValue::Room(uid) => *uid,
                        _ => {
                            // Assuming 'node' or 'id' has a way to get a span, or pass a placeholder span
                            self.reporter.error(Span { line: 1, col: 1 }, 
                                format!("Compiler Error: Identifier '{}' was expected to be an object or room, but it maps to an incompatible symbol type.", id));
                            // Safe sentinel that won't overwrite PLAYER_ID (0)
                            ObjectId(9999) 
                        }
                    };
                    let mut obj = GameObject::new(obj_id, Gender::Neuter);

                    self.symbols.enter_scope();
                    // self.symbols.insert("self".to_string(), SymbolValue::Object(obj.id));

                    for prop_def in props {
                        self.process_property(&mut obj, prop_def.node);
                    }
                    for t_def in triggers {
                        self.symbols.enter_scope();
                        self.symbols.next_local_slot = 0;
                        self.symbols.insert("self".to_string(), SymbolValue::LocalVar(0));
                        self.symbols.next_local_slot += 1;
                        let old_routine = self.current_routine;
                        self.current_routine = Some(RoutineKind::SystemHook);

                        let address = self.bytecode.len();
                        for statement in t_def.node.body {
                            self.compile_statement(statement);
                        }
                        self.bytecode.push(OpCode::Terminate);
                        self.symbols.exit_scope();
                        self.current_routine = old_routine;
                        let trigger_verb_id = VerbId::from(ActionType::SystemTick);
                        obj.scripts.insert(trigger_verb_id, address);
                    }
                    for v_def in verbs {
                        self.symbols.enter_scope();
                        self.symbols.next_local_slot = 0;
                        self.symbols.insert("self".to_string(), SymbolValue::LocalVar(0));
                        self.symbols.next_local_slot += 1;
                        let old_routine = self.current_routine;
                        self.current_routine = Some(RoutineKind::Verb);

                        for param_name in &v_def.node.params {
                            let slot = self.symbols.next_local_slot;
                            self.symbols.insert(param_name.clone(), SymbolValue::LocalVar(slot));
                            self.symbols.next_local_slot += 1;
                        }
                        let address = self.bytecode.len();
                        for statement in v_def.node.body {
                            self.compile_statement(statement);
                        }
                        self.bytecode.push(OpCode::Terminate);
                        self.symbols.exit_scope();
                        self.current_routine = old_routine;


                        let verb_id = match self.symbols.lookup(&v_def.node.verb_name) {
                            Some(SymbolValue::BuiltInVerb(action)) => VerbId::from(*action),
                            Some(SymbolValue::CustomVerb(id)) => *id,
                            _ => {
                                self.reporter.error(v_def.span, format!("Compiler Error: Undefined verb identifier '{}'", v_def.node.verb_name));
                                continue;
                            }
                        };
                        obj.scripts.insert(verb_id, address);
                    }
                    self.symbols.exit_scope();
                    self.initial_objects.insert(obj_id, obj);

                }
                ASTNode::VerbDecl { id, infinitive, singular_present, plural_present, forms } => {
                    let verb_id = match self.symbols.scopes[0].get(&id).unwrap() {
                        SymbolValue::CustomVerb(uid) => *uid,
                        _ => VerbId(0),
                    };
                    self.compiled_verbs.insert(verb_id, CompiledVerb { grammar: CustomVerbStrings {infinitive, singular_present, plural_present}, forms });
                }
                ASTNode::AdjectiveDef { id, stem, pattern } => {
                    let adj_id = match self.symbols.scopes[0].get(&id).unwrap() {
                        SymbolValue::Adjective(uid) => *uid,
                        // _ => panic!("Expected adjective type referece"),
                        _ => AdjectiveId(0),
                    };
                    let adj_pattern = pattern;
                    let adjective = Adjective {
                        stem: stem.to_string(),
                        pattern: adj_pattern,
                    };
                    self.compiled_adjectives.insert(adj_id, adjective);
                }
                ASTNode::FunctionDef { id, params, body } => {
                    self.symbols.enter_scope();
                    let old_routine = self.current_routine;
                    self.current_routine = Some(RoutineKind::Function);
                    self.symbols.next_local_slot = 0;
                    for param_name in &params {
                        let slot = self.symbols.next_local_slot;
                        self.symbols.insert(param_name.clone(), SymbolValue::LocalVar(slot));
                        self.symbols.next_local_slot += 1;
                    }
                    let address = self.bytecode.len();
                    self.symbols.insert_global(id.clone(), SymbolValue::Function(address as u32));
                    for statement in body {
                        self.compile_statement(statement);
                    }
                    self.bytecode.push(OpCode::PushNull);
                    self.bytecode.push(OpCode::ReturnWithValue);
                    self.symbols.exit_scope();
                    self.current_routine = old_routine;
                }
            }
        }
    }

    fn process_property(&mut self, obj: &mut GameObject, prop: PropertyDef) {
        match prop.name.as_str() {
            "names" | "name" | "ονομα" => {
                if let Expr::Map(entries) = prop.value.node {
                    for (case, name_str) in entries {
                        let idx = StringId(self.get_string_index(name_str));
                        obj.names.insert(case, idx);
                    }
                }
                return; // Exit early! Do not treat this as a raw property map insertion
            }
            "gender" | "γενος" => {
                if let Expr::Gender(g) = prop.value.node {
                    obj.gender = g;
                }
                return; // Exit early!
            }

            "description" | "περιγραφη" => {
                if let Expr::String(raw_string) = prop.value.node {
                    // Clean up multi-line layout spacing/indentation from the source file
                    let cleaned_string = raw_string.trim().to_string();
                    let idx = StringId(self.get_string_index(cleaned_string));
                    
                    obj.properties.insert(Property::Description, Value::String(idx));
                } else {
                    self.reporter.error(
                        prop.value.span,
                        "Compiler Error: The 'description' property must be a string literal.".to_string()
                    );
                }
                return;
            }
            _ => {}
        }
        if let Ok(property_enum) = prop.name.parse::<Property>() {
            let value = match prop.value.node {
                Expr::Identifier(target_name) => {
                    match self.symbols.lookup(&target_name) {
                        Some(SymbolValue::Room(uid)) | Some(SymbolValue::Object(uid)) => Value::Object(*uid),
                        Some(SymbolValue::Adjective(uid)) => Value::Int(uid.0 as i32),
                        _ => return,
                    }
                }
                Expr::Number(n) => Value::Int(n),
                Expr::String(s) => Value::String(StringId(self.get_string_index(s))),
                Expr::Bool(b) => Value::Int(b as i32),
                _ => return,
            };
            obj.properties.insert(property_enum, value);
        }
    }

    pub fn compile_expression(&mut self, expr: &Spanned<Expr>) {
        match &expr.node {
            Expr::Null => {
                self.bytecode.push(OpCode::PushNull);
            }
            Expr::Number(n) => {
                self.bytecode.push(OpCode::PushInt(*n));
            }
            Expr::String(s) => {
                let idx = StringId(self.get_string_index(s.clone()));
                self.bytecode.push(OpCode::PushStr(idx));
            }
            Expr::Identifier(name) => {
                let symbol = self.symbols.lookup(&name).cloned();
                match symbol {
                    Some(SymbolValue::GlobalVar(slot)) => {
                        self.bytecode.push(OpCode::GetGlobal(slot as usize));
                    }
                    Some(SymbolValue::LocalVar(slot)) => {
                        self.bytecode.push(OpCode::GetLocal(slot as usize));
                    }
                    Some(SymbolValue::Property(property)) => {
                        self.bytecode.push(OpCode::PushObj(SYSTEM_ID));
                        self.bytecode.push(OpCode::PushInt(property as i32));
                        self.bytecode.push(OpCode::GetProp);
                    }
                    Some(SymbolValue::Object(obj_id)) | Some(SymbolValue::Room(obj_id)) => {
                        self.bytecode.push(OpCode::PushObj(obj_id));
                    }
                    Some(SymbolValue::BuiltInVerb(action)) => {
                        self.bytecode.push(OpCode::PushInt(VerbId::from(action).0 as i32));
                    }
                    Some(SymbolValue::CustomVerb(verb_id)) => {
                        self.bytecode.push(OpCode::PushInt(verb_id.0 as i32));
                    }
                    _ => {
                        self.reporter.error(
                            expr.span,
                            format!("Compiler Error: Undefined identifier '{}'", name),
                        );
                        self.bytecode.push(OpCode::PushInt(0));
                    }
                }
            }
            Expr::Binary { left, op, right } => {
                self.compile_expression(&left);
                self.compile_expression(&right);
                match op {
                    Token::Plus => self.bytecode.push(OpCode::Add),
                    Token::Minus => self.bytecode.push(OpCode::Sub),
                    Token::Star => self.bytecode.push(OpCode::Mul),
                    Token::Slash => self.bytecode.push(OpCode::Div),
                    Token::DoubleEqual => self.bytecode.push(OpCode::Eq),
                    Token::Greater => self.bytecode.push(OpCode::Gt),
                    Token::Less => self.bytecode.push(OpCode::Lt),
                    _ => {
                        self.reporter.error(
                            expr.span,
                            format!("Compiler Error: Unsupported binary operator '{:?}'", op),
                        );
                        self.bytecode.push(OpCode::Add);
                    }
                }
            }
            Expr::Resolved { case, target } => {
                // Push the target Object ID
                self.compile_expression(&target);
                self.bytecode.push(OpCode::Dup);
                self.bytecode
                    .push(OpCode::PushInt(Property::Adjective as i32));
                self.bytecode.push(OpCode::GetProp);

                self.bytecode.push(OpCode::PushInt(*case as i32));
                self.bytecode.push(OpCode::PrintResolved);
            }
            Expr::LinguisticAction { rule, target } => match rule {
                GrammarRule::Case(c) => {
                    self.compile_expression(&target);
                    self.bytecode.push(OpCode::Dup);
                    self.bytecode
                        .push(OpCode::PushInt(Property::Adjective as i32));
                    self.bytecode.push(OpCode::GetProp);

                    self.bytecode.push(OpCode::PushInt(*c as i32));
                    self.bytecode.push(OpCode::PrintResolved);
                }
                GrammarRule::Article(c) => {
                    self.compile_expression(&target);
                    self.bytecode.push(OpCode::PushInt(*c as i32));
                    self.bytecode.push(OpCode::PrintArt);
                }
                GrammarRule::Preposition => {
                    self.compile_expression(&target);
                    self.bytecode.push(OpCode::PushInt(Case::Accusative as i32));
                    self.bytecode.push(OpCode::PrintPrep);
                }
            },
            Expr::Call {
                function_name,
                args,
            } => match function_name.as_str() {
                "get_prop" | "παρε_ιδιοτητα" => self.compile_get_prop(&args, expr.span),
                "set_prop" | "βαλε_ιδιοτητα" => self.compile_set_prop(&args, expr.span),
                "len" | "μηκος" => self.compile_len(&args, expr.span),
                _ => {
                    for arg in args.iter() {
                        self.compile_expression(&arg);
                    }
                    if let Some(SymbolValue::Function(addr)) = self.symbols.lookup(&function_name) {
                        self.bytecode.push(OpCode::PushInt(*addr as i32));
                        self.bytecode.push(OpCode::Call(args.len()));
                    } else {
                        self.reporter.error(
                            expr.span,
                            format!(
                                "Compiler Error: Call to undefined function: {}",
                                function_name
                            ),
                        );
                        self.bytecode.push(OpCode::PushInt(0));
                    }
                }
            },
            Expr::Bool(b) => {
                let val = if *b { 1 } else { 0 };
                self.bytecode.push(OpCode::PushInt(val));
            }
            Expr::Unary { op, expr } => {
                self.compile_expression(expr);
                match op {
                    Token::Minus => self.bytecode.push(OpCode::Neg),
                    Token::Bang => self.bytecode.push(OpCode::Not),
                    _ => unreachable!("Invalid unary operator in AST"),
                }
            }
            Expr::Dot { left, right } => {
                self.compile_expression(left);
                if let Some(SymbolValue::Property(prop)) = self.symbols.lookup(right) {
                    self.bytecode.push(OpCode::PushInt(*prop as i32));
                    self.bytecode.push(OpCode::GetProp);
                } else {
                    self.reporter.error(expr.span, 
                        format!("Compiler Error: '{}' is not a valid property name.", right));
                }
            }
            Expr::List(elements) => {
                let len = elements.len() as u32;
                for elem in elements {
                    self.compile_expression(elem);
                }
                self.bytecode.push(OpCode::BuildList(len));
            }
            Expr::Index { left, index } => {
                self.compile_expression(left);
                self.compile_expression(index);
                self.bytecode.push(OpCode::IndexGet);
            }
            _ => {
                self.reporter.error(
                    expr.span,
                    format!(
                        "Compiler Error: Unsupported expression layout {:?}",
                        expr.node
                    ),
                );
            }
        }
    }

    fn compile_statement(&mut self, stmt: Spanned<Statement>) {
        match stmt.node {
            Statement::PrintTemplate(parts) => {
                for expr in parts {
                    match &expr.node {
                        Expr::String(s) => {
                            if s.is_empty() {
                                continue;
                            }
                            let idx = StringId(self.get_string_index(s.clone()));
                            self.bytecode.push(OpCode::PushStr(idx));
                            self.bytecode.push(OpCode::Print);
                        }
                        Expr::LinguisticAction { rule, target } => {
                            match rule {
                                GrammarRule::Case(c) => {
                                    self.compile_expression(&target);

                                    self.bytecode.push(OpCode::Dup);
                                    self.bytecode
                                        .push(OpCode::PushInt(Property::Adjective as i32));
                                    self.bytecode.push(OpCode::GetProp);

                                    self.bytecode.push(OpCode::PushInt(*c as i32));
                                    self.bytecode.push(OpCode::PrintResolved);
                                }
                                GrammarRule::Preposition => {
                                    self.compile_expression(&target);
                                    self.bytecode.push(OpCode::PushInt(Case::Accusative as i32));
                                    self.bytecode.push(OpCode::PrintPrep);
                                }
                                GrammarRule::Article(c) => {
                                    self.compile_expression(&target);
                                    self.bytecode.push(OpCode::PushInt(*c as i32));
                                    self.bytecode.push(OpCode::PrintArt);
                                }
                            }
                        }
                        _ => {
                            self.compile_expression(&expr);
                            self.bytecode.push(OpCode::Print);
                        }
                    }
                }
            }
            Statement::Print(expr) => {
                self.compile_expression(&expr);
                self.bytecode.push(OpCode::Print);
            }
            Statement::LocalDecl { name, value } => {
                self.compile_expression(&value);
                let stack_slot = self.symbols.next_local_slot;
                self.symbols.insert(name,SymbolValue::LocalVar(stack_slot));
                self.symbols.next_local_slot += 1;
                // self.bytecode.push(OpCode::SetLocal(stack_slot as usize));
            }
            Statement::Assign { target, value } => {
                self.compile_assignment(target, value, stmt.span);
            }
            Statement::ExprStmt(expr) => {
                self.compile_expression(&expr);
                self.bytecode.push(OpCode::Pop); // Clean up the stack
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.compile_if_statement(condition, then_branch, else_branch);
            }
            Statement::While { condition, body } => {
                self.compile_while_statement(condition, body);
            }
            Statement::ForIn { .. } => {
                let desugared = stmt.node.desugar(stmt.span);
                for s in desugared {
                    self.compile_statement(s);
                }

            }
            Statement::Match { expr, arms } => {
                self.compile_match_statement(expr, arms);
            }
            Statement::Return(expr) => {
                if let Some(expr) = expr {
                    if self.current_routine == Some(RoutineKind::Verb) {
                        self.reporter.error(stmt.span, "Syntax Error: Verbs cannot return a value. Use a bare 'return;'".into());
                        return;
                    }
                    self.compile_expression(&expr);
                    self.bytecode.push(OpCode::ReturnWithValue);
                } else {
                    match self.current_routine {
                        Some(RoutineKind::Function) => {
                            self.bytecode.push(OpCode::Return);
                        },
                        Some(RoutineKind::Verb) | Some(RoutineKind::SystemHook) | None => {
                            self.bytecode.push(OpCode::Terminate);
                        },
                    }
                }
            }
            Statement::AssignProperty { object, property, value } => {
                self.compile_expression(&object);
                if let Some(SymbolValue::Property(prop)) = self.symbols.lookup(&property) {
                    self.bytecode.push(OpCode::PushInt(*prop as i32));
                    self.compile_expression(&value);
                    self.bytecode.push(OpCode::SetProp);
                    self.bytecode.push(OpCode::Pop);
                } else {
                    self.reporter.error(stmt.span,
                        format!("Compiler Error: '{}' is not a valid property name for assignment", property));
                    self.bytecode.push(OpCode::Pop);
                }
            }
        }
    }
    fn compile_assignment(&mut self, target: String, value: Spanned<Expr>, span: Span) {
        let symbol = self.symbols.lookup(&target).cloned();
        match symbol {
            Some(SymbolValue::Property(property)) => {
                self.bytecode.push(OpCode::PushObj(SYSTEM_ID));
                self.bytecode.push(OpCode::PushInt(property as i32));
                self.compile_expression(&value);
                self.bytecode.push(OpCode::SetProp);
                self.bytecode.push(OpCode::Pop);
            }
            Some(SymbolValue::LocalVar(slot)) => {
                self.compile_expression(&value);
                self.bytecode.push(OpCode::SetLocal(slot as usize));
            }
            Some(SymbolValue::GlobalVar(slot)) => {
                self.compile_expression(&value);
                self.bytecode.push(OpCode::SetGlobal(slot as usize));
            }
            // Dynamic global
            None => {
                let slot = self.symbols.next_global_slot;
                self.symbols.next_global_slot += 1;
                self.symbols.insert_global(target, SymbolValue::GlobalVar(slot));
                self.compile_expression(&value);
                self.bytecode.push(OpCode::SetGlobal(slot as usize));
            }
            Some(other) => {
                self.reporter.error(span, format!("Compiler Error: Assignment target '{}' resolves to an unbindable symbol type {:?}", target, other));
            }
        }
    }
    fn compile_match_statement(&mut self, expr: Spanned<Expr>, arms: Vec<MatchArm>) {
        // 1. Evaluate the core target expression (leaves it sitting on stack)
        self.compile_expression(&expr);

        let mut end_jump_indices = Vec::new();
        let mut previous_arm_failed_jump: Option<usize> = None;

        for arm in arms {
            // If the previous full match arm failed, point its Jumpz here
            if let Some(jumpz_idx) = previous_arm_failed_jump {
                let current_arm_start = self.bytecode.len() as i32;
                self.bytecode[jumpz_idx] = OpCode::Jumpz(current_arm_start);
            }

            // Check if the very first choice is the wildcard fallback '_'
            let is_wildcard = match arm.patterns.first().map(|p| &p.node) {
                Some(Expr::Identifier(name)) => name == "_",
                _ => false,
            };

            if is_wildcard {
                // Wildcard match always succeeds. Clean up the evaluated core expression
                self.bytecode.push(OpCode::Pop);

                for stmt in arm.body {
                    self.compile_statement(stmt);
                }

                previous_arm_failed_jump = None;
                break;
            } else {
                let mut body_match_jumps = Vec::new();
                let mut next_pattern_failed_jump: Option<usize> = None;

                // Loop through every alternative pattern separated by '|' inside this single arm
                let total_patterns = arm.patterns.len();
                for (idx, pattern_expr) in arm.patterns.into_iter().enumerate() {
                    
                    // If a previous sub-pattern in this arm failed, it lands here to try the next one
                    if let Some(jumpz_idx) = next_pattern_failed_jump {
                        let sub_pattern_start = self.bytecode.len() as i32;
                        self.bytecode[jumpz_idx] = OpCode::Jumpz(sub_pattern_start);
                    }

                    self.bytecode.push(OpCode::Dup);
                    self.compile_expression(&pattern_expr);
                    self.bytecode.push(OpCode::Eq);

                    if idx < total_patterns - 1 {
                        // If true, we matched! Jump straight to the arm body execution.
                        let jumpz_idx = self.bytecode.len();
                        self.bytecode.push(OpCode::Jumpz(0)); 
                        next_pattern_failed_jump = Some(jumpz_idx);

                        let jump_to_body_idx = self.bytecode.len();
                        self.bytecode.push(OpCode::Jump(0));
                        body_match_jumps.push(jump_to_body_idx);
                    } else {
                        // Last sub-pattern alternative in this arm.
                        let jumpz_idx = self.bytecode.len();
                        self.bytecode.push(OpCode::Jumpz(0));
                        previous_arm_failed_jump = Some(jumpz_idx);
                    }
                }

                let body_start_addr = self.bytecode.len() as i32;
                for jump_idx in body_match_jumps {
                    self.bytecode[jump_idx] = OpCode::Jump(body_start_addr);
                }
                self.bytecode.push(OpCode::Pop);
                for stmt in arm.body {
                    self.compile_statement(stmt);
                }

                // Exit the entire match block completely upon finishing the body
                let jump_end_index = self.bytecode.len();
                self.bytecode.push(OpCode::Jump(0));
                end_jump_indices.push(jump_end_index);
            }
        }

        let fall_through_end = self.bytecode.len() as i32;
        if let Some(jumpz_idx) = previous_arm_failed_jump {
            self.bytecode[jumpz_idx] = OpCode::Jumpz(fall_through_end);
            // Clean unmatched core expression off the stack
            self.bytecode.push(OpCode::Pop); 
        }

        let absolute_match_end = self.bytecode.len() as i32;
        for jump_idx in end_jump_indices {
            self.bytecode[jump_idx] = OpCode::Jump(absolute_match_end);
        }
    }
    fn compile_while_statement(&mut self, condition: Spanned<Expr>, body: Vec<Spanned<Statement>>) {
        let loop_start_addr = self.bytecode.len() as i32;
        self.compile_expression(&condition);
        let jumpz_addr_index = self.bytecode.len();
        self.bytecode.push(OpCode::Jumpz(0));
        for stmt in body {
            self.compile_statement(stmt);
        }
        self.bytecode.push(OpCode::Jump(loop_start_addr));
        let final_end = self.bytecode.len() as i32;
        self.bytecode[jumpz_addr_index] = OpCode::Jumpz(final_end);

    }
    fn compile_if_statement(
        &mut self,
        condition: Spanned<Expr>,
        then_branch: Vec<Spanned<Statement>>,
        else_branch: Option<Vec<Spanned<Statement>>>,
    ) {
        self.compile_expression(&condition);
        // Emit jumpz to else branch
        // Address 0 is a dummy address
        let jumpz_addr_index = self.bytecode.len();
        self.bytecode.push(OpCode::Jumpz(0));
        for stmt in then_branch {
            self.compile_statement(stmt);
        }
        if let Some(else_stmts) = else_branch {
            let jump_end_addr_index = self.bytecode.len();
            self.bytecode.push(OpCode::Jump(0));

            // Fixup: Point the Jumpz to this Else start
            let else_start = self.bytecode.len() as i32;
            self.bytecode[jumpz_addr_index] = OpCode::Jumpz(else_start);
            for stmt in else_stmts {
                self.compile_statement(stmt);
            }
            // Fixup: Point the Jump from the start of the else to the current end
            let final_end = self.bytecode.len() as i32;
            self.bytecode[jump_end_addr_index] = OpCode::Jump(final_end);
        } else {
            // No else branch, just point jumpz to the current address
            let final_end = self.bytecode.len() as i32;
            self.bytecode[jumpz_addr_index] = OpCode::Jumpz(final_end)
        }
    }
    fn compile_get_prop(&mut self, args: &Vec<Spanned<Expr>>, span: Span) {
        if args.len() != 2 {
            self.reporter.error(span, format!("Compiler Error: get_prop expects 2 arguments: (object, property_name), found {}", args.len()));
        }
        self.compile_expression(&args[0]); // Object ID
        match &args[1].node {
            Expr::Identifier(prop_name) => {
                if let Some(SymbolValue::Property(prop)) = self.symbols.lookup(prop_name) {
                    self.bytecode.push(OpCode::PushInt(*prop as i32));
                } else {
                    self.reporter.error(
                        span,
                        format!(
                            "Compiler Error: Key '{}' is not a valid property name for get_prop",
                            prop_name
                        ),
                    );
                }
            }
            _ => self.compile_expression(&args[1]),
        }
        self.bytecode.push(OpCode::GetProp);
    }
    fn compile_set_prop(&mut self, args: &Vec<Spanned<Expr>>, span: Span) {
        if args.len() != 3 {
            self.reporter.error(span, format!("Compiler Error: set_prop expects 3 arguments: (object, property_name, value), found {}", args.len()));
        }
        self.compile_expression(&args[0]); // Object ID
        match &args[1].node {
            Expr::Identifier(prop_name) => {
                if let Some(SymbolValue::Property(prop)) = self.symbols.lookup(prop_name) {
                    self.bytecode.push(OpCode::PushInt(*prop as i32));
                } else {
                    self.reporter.error(
                        span,
                        format!(
                            "Compiler Error: Key '{}' is not a valid property name for set_prop",
                            prop_name
                        ),
                    );
                }
            }
            _ => self.compile_expression(&args[1]),
        }
        self.compile_expression(&args[2]); // Value
        self.bytecode.push(OpCode::SetProp);
    }
    fn compile_len(&mut self, args: &Vec<Spanned<Expr>>, span: Span) {
        if args.len() != 1 {
            self.reporter.error(span, format!("len() expects exactly 1 argument, found {}", args.len()));
            return;
        }
        self.compile_expression(&args[0]);
        self.bytecode.push(OpCode::ListLen);

    }
    pub fn generate_startup_script(&mut self) {
        // Position the player (ID 0) in the 'start' room if that's defined
        if let Some(SymbolValue::Room(room_id)) = self.symbols.lookup("start") {
            self.bytecode.push(OpCode::PushObj(PLAYER_ID));
            self.bytecode
                .push(OpCode::PushInt(Property::Location as i32));
            self.bytecode.push(OpCode::PushObj(*room_id)); // Target Room ID
            self.bytecode.push(OpCode::SetProp);
            self.bytecode.push(OpCode::Pop);
        } else {
            self.reporter.error(
                Span { line: 1, col: 1 },
                "Compiler Error: No 'start' room defined in the source script".to_string(),
            );
        }
        if self.symbols.lookup("init").is_some() {
            self.init_fixup_idx = Some(self.bytecode.len());
            self.bytecode.push(OpCode::PushInt(0));
            self.bytecode.push(OpCode::Call(0));
        }

        // self.bytecode.push(OpCode::PushInt(Verb::Look as i32));
        // self.bytecode.push(OpCode::PrintVerb);
        self.bytecode.push(OpCode::Terminate);
    }

    pub fn compile(mut self) -> Result<GameImage, ()> {
        self.run_discovery_pass();
        self.generate_startup_script();
        self.run_generation_pass();
        if let Some(fixup_idx) = self.init_fixup_idx {
            if let Some(SymbolValue::Function(addr)) = self.symbols.lookup("init") {
                self.bytecode[fixup_idx] = OpCode::PushInt(*addr as i32);
            }
        }
        if self.reporter.has_errors() {
            return Err(());
        }
        Ok(GameImage {
            bytecode: self.bytecode,
            string_table: self.string_table,
            objects: self.initial_objects,
            verbs: self.compiled_verbs,
            adjectives: self.compiled_adjectives,
            adj_dict: HashMap::new(),
            noun_dict: HashMap::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::lexer::Lexer;
    use crate::compiler::parser::Parser;
    use crate::compiler::reporter::Reporter;

    fn compile_test_input(input: &str) -> Vec<OpCode> {
        let mut reporter = Reporter::new();
        let tokens = Lexer::new(input, &mut reporter).tokenize();
        let mut parser = Parser::new(tokens, &mut reporter);
        let program = parser.parse_program();

        let compiler = Compiler::new(program, &mut reporter);
        let compiled = compiler.compile();

        // If compilation fails, print out the exact line and error details before panicking
        if reporter.has_errors() {
            println!("\n--- Compiler Diagnostics For Test Failure ---");
            reporter.print_diagnostics(input);
            println!("---------------------------------------------\n");
        }

        let game_image = compiled.expect("Test input failed compilation checks");
        game_image.bytecode
    }

    #[test]
    fn test_compile_plain_string_literal() {
        let input = r#"
            room start {}
            function test() {
                print "Hello world";
            }
        "#;
        let ops = compile_test_input(input);
        assert!(ops.iter().any(|op| matches!(op, OpCode::Print)));
    }

    #[test]
    fn test_compile_template_with_math_and_globals() {
        let input = r#"
            room start {}
            function test() {
                print "Your score is now {score + 10}!";
            }
        "#;
        let ops = compile_test_input(input);

        let has_arithmetic = ops.iter().any(|op| matches!(op, OpCode::Add));
        let print_count = ops.iter().filter(|op| matches!(op, OpCode::Print)).count();

        assert!(
            has_arithmetic,
            "Compiler failed to emit OpCode::Add for inner template expression"
        );
        assert!(
            print_count >= 2,
            "Expected print instructions for split template blocks"
        );
    }

    #[test]
    fn test_compile_linguistic_name_macro() {
        let input = r#"
            room start {}
            function test() {
                print "{name:Nom: self}";
            }
        "#;
        let ops = compile_test_input(input);
        assert!(
            ops.iter().any(|op| matches!(op, OpCode::PrintResolved)),
            "Should emit PrintResolved instruction"
        );
    }

    #[test]
    fn test_compile_linguistic_article_and_preposition() {
        let input = r#"
            room start {}
            function test() {
                print "{art:Acc: self} {prep: self}";
            }
        "#;
        let ops = compile_test_input(input);
        assert!(
            ops.iter().any(|op| matches!(op, OpCode::PrintArt)),
            "Should emit PrintArt instruction"
        );
        assert!(
            ops.iter().any(|op| matches!(op, OpCode::PrintPrep)),
            "Should emit PrintPrep instruction"
        );
    }

    #[test]
    fn test_compile_complex_nested_math_in_template() {
        let input = r#"
            room start {}
            function math_test() {
                print "Calculation result: {(5 + 3) * (20 - score / 2)} units.";
            }
        "#;
        let ops = compile_test_input(input);

        let has_add = ops.iter().any(|op| matches!(op, OpCode::Add));
        let has_sub = ops.iter().any(|op| matches!(op, OpCode::Sub));
        let has_mul = ops.iter().any(|op| matches!(op, OpCode::Mul));
        let has_div = ops.iter().any(|op| matches!(op, OpCode::Div));
        let has_get_prop = ops.iter().any(|op| matches!(op, OpCode::GetProp));

        assert!(has_add);
        assert!(has_sub);
        assert!(has_mul);
        assert!(has_div);
        assert!(has_get_prop);
    }

    #[test]
    fn test_compile_back_to_back_linguistic_macros_no_spaces() {
        let input = r#"
            room start {}
            function macro_bleed_test() {
                print "{prep:self}{art:Nom:self}{name:Nom:self}";
            }
        "#;
        let ops = compile_test_input(input);

        let print_prep_idx = ops.iter().position(|op| matches!(op, OpCode::PrintPrep));
        let print_art_idx = ops.iter().position(|op| matches!(op, OpCode::PrintArt));
        let print_resolved_idx = ops
            .iter()
            .position(|op| matches!(op, OpCode::PrintResolved));

        assert!(print_prep_idx.is_some());
        assert!(print_art_idx.is_some());
        assert!(print_resolved_idx.is_some());

        assert!(print_prep_idx.unwrap() < print_art_idx.unwrap());
        assert!(print_art_idx.unwrap() < print_resolved_idx.unwrap());
    }

    #[test]
    fn test_compile_macro_with_nested_function_call_target() {
        let input = r#"
            room start {}
            function get_target() {}
            function evaluation_test() {
                print "You look closely at {name:Acc: get_target()}.";
            }
        "#;
        let ops = compile_test_input(input);

        // Synchronized to match the parameterless bare OpCode::Call variant
        let call_idx = ops.iter().position(|op| matches!(op, OpCode::Call(0)));
        let print_resolved_idx = ops
            .iter()
            .position(|op| matches!(op, OpCode::PrintResolved));

        assert!(call_idx.is_some(), "Expected an OpCode::Call sequence to be emitted");
        assert!(print_resolved_idx.is_some());
        assert!(call_idx.unwrap() < print_resolved_idx.unwrap());
    }

    #[test]
    fn test_compile_mixed_template_with_interleaved_property_mutations() {
        let input = r#"
            room start {}
            function transaction() {
                score = 50;
                print "Status: score is {score}, location is {location}.";
            }
        "#;
        let ops = compile_test_input(input);

        let has_set_prop = ops.iter().any(|op| matches!(op, OpCode::SetProp));
        let get_prop_count = ops
            .iter()
            .filter(|op| matches!(op, OpCode::GetProp))
            .count();

        assert!(has_set_prop, "Native assignment to a property must emit an OpCode::SetProp byte sequence");
        assert!(get_prop_count >= 2, "Template evaluation must parse properties out via OpCode::GetProp requests");
        
        let has_pop = ops.iter().any(|op| matches!(op, OpCode::Pop));
        assert!(has_pop, "Assignments must cleanly pop leftover values to leave the evaluation stack balanced");
    }

    #[test]
    fn test_implicit_global_generation() {
        let input = r#"
            room start {}
            function create_global() {
                implicit_var = 42;
            }
        "#;
        let ops = compile_test_input(input);

        let has_set_global = ops.iter().any(|op| matches!(op, OpCode::SetGlobal(_)));
        assert!(has_set_global, "Undeclared target symbols should auto-allocate an implicit root global slot");
    }

    #[test]
    fn test_verb_termination_vs_function_return() {
        // FIXED: Added mandatory 'room start {}' block requirement
        let input = r#"
            room start {}
            object chest {
                verb open() {
                    print "You opened it.";
                    return;
                }
            }
            function standard_routine() {
                return;
            }
        "#;
        let ops = compile_test_input(input);

        let has_terminate = ops.iter().any(|op| matches!(op, OpCode::Terminate));
        let has_return = ops.iter().any(|op| matches!(op, OpCode::Return));

        assert!(has_terminate, "A bare return inside an interactive object verb body must translate directly to Terminate");
        assert!(has_return, "A bare return inside a globally declared function must translate to standard Return");
    }

    #[test]
    fn test_compile_function_with_parameters_evaluation() {
        let input = r#"
            room start {}
            function calculate_total(price, tax) {
                print price + tax;
            }
        "#;
        let ops = compile_test_input(input);
    
        // We expect to find two GetLocal ops inside the function body for 'price' and 'tax'
        let get_local_indices: Vec<usize> = ops
            .iter()
            .filter_map(|op| match op {
                OpCode::GetLocal(idx) => Some(*idx),
                _ => None,
            })
            .collect();
    
        assert_eq!(
            get_local_indices.len(), 
            2, 
            "Should generate exactly 2 local variable lookups"
        );
        // They should correspond to local slots 0 and 1
        assert!(get_local_indices.contains(&0));
        assert!(get_local_indices.contains(&1));
    
        // Ensure the addition opcode is generated
        let has_add = ops.iter().any(|op| matches!(op, OpCode::Add));
        assert!(has_add, "Should find an Add opcode for 'price + tax'");
    }
    #[test]
    fn test_compile_function_call_with_literal_arguments() {
        // Defining the target function BEFORE main so its generated address is known
        let input = r#"
            room start {}
            function calculate_total(price, tax) {}
            function main() {
                calculate_total(100, 15);
            }
        "#;
        let ops = compile_test_input(input);
    
        // 1. Find the Call opcode that handles 2 arguments
        let call_idx = ops.iter().position(|op| matches!(op, OpCode::Call(2)));
        assert!(call_idx.is_some(), "Should contain an OpCode::Call(2) instruction matching the 2 arguments");
        let call_pos = call_idx.unwrap();
        
        assert!(
            call_pos >= 3,
            "Stack must have arguments and the function address pushed prior to the Call instruction"
        );
        
        let op_dest_addr = &ops[call_pos - 1];
        let op_minus_2 = &ops[call_pos - 2];
        let op_minus_3 = &ops[call_pos - 3];
    
        // 2. Verify that the instruction right before Call is a PushInt (the function address)
        assert!(
            matches!(op_dest_addr, OpCode::PushInt(_)),
            "Expected an OpCode::PushInt representing the destination address right before Call, found {:?}",
            op_dest_addr
        );
    
        // 3. Verify that both literal arguments (100 and 15) are pushed right before the address
        let mut found_100 = false;
        let mut found_15 = false;
    
        if let OpCode::PushInt(val) = op_minus_2 {
            if *val == 100 { found_100 = true; }
            if *val == 15 { found_15 = true; }
        }
        if let OpCode::PushInt(val) = op_minus_3 {
            if *val == 100 { found_100 = true; }
            if *val == 15 { found_15 = true; }
        }
    
        assert!(
            found_100 && found_15, 
            "The arguments 100 and 15 were not found sitting on the stack before the call sequence. Found: {:?}", 
            vec![op_minus_3, op_minus_2]
        );
    }
    #[test]
    fn test_compile_function_call_with_expression_arguments() {
        let input = r#"
            room start {}
            function get_base_score() {
                return 50;
            }
            function process(result) {}
            
            function controller() {
                process(get_base_score() + 10);
            }
        "#;
        let ops = compile_test_input(input);
    
        // Sequence verification checklist: 
        // 1. Call get_base_score()
        // 2. PushInt(10)
        // 3. Add
        // 4. Call process(...)
        let first_call_idx = ops.iter().position(|op| matches!(op, OpCode::Call(_)));
        let add_idx = ops.iter().position(|op| matches!(op, OpCode::Add));
        let second_call_idx = ops.iter().rposition(|op| matches!(op, OpCode::Call(_)));
    
        assert!(first_call_idx.is_some(), "Missing intermediate function call");
        assert!(add_idx.is_some(), "Missing Add operation for complex argument");
        assert!(second_call_idx.is_some(), "Missing outer wrapper function call");
    
        assert!(
            first_call_idx.unwrap() < add_idx.unwrap(),
            "Must invoke get_base_score() before adding 10"
        );
        assert!(
            add_idx.unwrap() < second_call_idx.unwrap(),
            "Must perform the addition before invoking the outer process() call"
        );
    }
    #[test]
    fn test_compile_dot_notation_read_and_write() {
        let input = r#"
            room start {}
            function dot_notation_test() {
                self.location = start;
                print self.location;
            }
        "#;
        let ops = compile_test_input(input);

        // Verify write pipeline (self.location = start;)
        let has_set_prop = ops.iter().any(|op| matches!(op, OpCode::SetProp));
        assert!(has_set_prop, "Should emit OpCode::SetProp for dot-notation assignments");

        // Verify read pipeline (print self.location;)
        let has_get_prop = ops.iter().any(|op| matches!(op, OpCode::GetProp));
        assert!(has_get_prop, "Should emit OpCode::GetProp for dot-notation reads");

        // Ensure statement stack balancing works for dot mutations
        let pop_count = ops.iter().filter(|op| matches!(op, OpCode::Pop)).count();
        assert!(pop_count >= 1, "Dot-notation assignments must pop the leftover value from the stack");
    }

    #[test]
    fn test_compile_while_loop_with_list() {
        // Wrap the verb inside a valid 'room start' block 
        // so it complies with your compiler's top-level constraints
        let input = r#"
            verb test_loop {}
            room start {
                name = "Starting Room";
                
                verb test_loop {
                    local my_list = [10, 20];
                    local sum = 0;
                    local i = 0;
                    
                    while i < 2 {
                        sum = sum + my_list[i];
                        i = i + 1;
                    }
                }
            }
        "#;
    
        // Use your test runner helper
        let bytecode = compile_test_input(input);
    
        // Print the bytecode to stdout during tests so you can verify it visually via `cargo test -- --nocapture`
        println!("--- Compiled Bytecode Output ---");
        for (idx, op) in bytecode.iter().enumerate() {
            println!("{:04}: {:?}", idx, op);
        }
        println!("--------------------------------");
    
        // Basic structural assertions to make sure the essential parts compiled
        assert!(bytecode.contains(&OpCode::BuildList(2)), "Should compile array literal [10, 20]");
        assert!(bytecode.contains(&OpCode::IndexGet), "Should compile index lookup my_list[i]");
    
        // Verify control flow jumps exist
        let has_jumpz = bytecode.iter().any(|op| matches!(op, OpCode::Jumpz(_)));
        let has_jump = bytecode.iter().any(|op| matches!(op, OpCode::Jump(_)));
        
        assert!(has_jumpz, "Loop should contain a conditional forward Jumpz");
        assert!(has_jump, "Loop should contain an unconditional backward Jump");
    
        // Look up the exact locations of the Jumps to check the backpatching addresses
        let jumpz_pos = bytecode.iter().position(|op| matches!(op, OpCode::Jumpz(_))).unwrap();
        let jump_pos = bytecode.iter().position(|op| matches!(op, OpCode::Jump(_))).unwrap();
    
        if let OpCode::Jumpz(exit_addr) = bytecode[jumpz_pos] {
            // The Jumpz destination should skip past the loop body, aiming directly after the backward Jump
            assert_eq!(exit_addr, (jump_pos + 1) as i32, "Jumpz should point exactly to the instruction after Jump");
        }
    
        if let OpCode::Jump(loop_start_addr) = bytecode[jump_pos] {
            // The backward jump should point somewhere before the Jumpz instruction (where the condition evaluation began)
            assert!(loop_start_addr < jumpz_pos as i32, "Backward jump should return to the condition check");
        }
    }

    #[test]
    fn test_compile_for_in_loop() {
        let input = r#"
            verb test_loop {}
            room start {
                verb test_loop {
                    local items = [10, 20, 30];
                    local sum = 0;
                    
                    for x in items {
                        sum = sum + x;
                    }
                }
            }
        "#;
    
        // This triggers tokenization, parsing, AST desugaring, and compilation
        let bytecode = compile_test_input(input);
    
        println!("--- Compiled For-In Loop Bytecode ---");
        for (idx, op) in bytecode.iter().enumerate() {
            println!("{:04}: {:?}", idx, op);
        }
        println!("-------------------------------------");
    
        // 1. Verify the list construction is intact
        assert!(bytecode.contains(&OpCode::BuildList(3)), "Should compile the initial array");
    
        // 2. Verify that our desugared len() function was intercepted and compiled
        assert!(bytecode.contains(&OpCode::ListLen), "Desugaring must inject OpCode::ListLen");
    
        // 3. Verify control flow jump opcodes exist (proves it successfully transformed into a while loop)
        let has_jumpz = bytecode.iter().any(|op| matches!(op, OpCode::Jumpz(_)));
        let has_jump = bytecode.iter().any(|op| matches!(op, OpCode::Jump(_)));
        
        assert!(has_jumpz, "Desugared loop must contain a forward conditional Jumpz");
        assert!(has_jump, "Desugared loop must contain a backward Jump");
    
        // 4. Verify that the loop utilizes index lookups under the hood to extract 'x'
        assert!(bytecode.contains(&OpCode::IndexGet), "Desugared loop body must fetch elements via IndexGet");
    }

}
