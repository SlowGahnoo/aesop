use std::usize;

use crate::vm::actions::*;
use crate::vm::grammar::*;
use crate::vm::opcodes::*;
use crate::vm::types::*;
use crate::vm::world::*;

use tracing::debug;

fn format_compact_stack(stack: &[Value]) -> String {
    fn format_value(value: &Value) -> String {
        match value {
            Value::Int(n) => n.to_string(),
            Value::Object(ObjectId(id)) => format!("Obj({})", id),
            Value::String(StringId(id)) => format!("Str({})", id),
            Value::Null => "Null".to_string(),
            Value::List(elements) => {
                let inner: Vec<String> = elements.iter().map(format_value).collect();
                format!("List([{}])", inner.join(", "))
            }
        }
    }
    let elements: Vec<String> = stack.iter().map(format_value).collect();
    format!("[{}]", elements.join(", "))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeError {
    StackUnderflow,
    TypeMismatch { expected: String, found: Value },
    InvalidPropertyId(i32),
    InvalidCaseId(i32),
    InvalidDirectionId(i32),
    InvalidVerbId(VerbId),
    NonExistentObject(ObjectId),
    DivisionByZero,
    IndexOutOfBounds { index: i32, length: usize },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ExecutionStatus {
    Success,
    SuspendedForAmbiguity { candidates: Vec<ObjectId> },
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeError::StackUnderflow => write!(f, "Runtime Error: Stack Underflow"),
            RuntimeError::TypeMismatch { expected, found } => {
                write!(
                    f,
                    "RuntimeError: Type Mismatch. Expected {}, found {:?}",
                    expected, found
                )
            }
            RuntimeError::InvalidPropertyId(id) => {
                write!(f, "Runtime Error: Invalid Property ID {}", id)
            }
            RuntimeError::InvalidCaseId(id) => write!(f, "RuntimeError: Invalid Case ID {}", id),
            RuntimeError::InvalidDirectionId(id) => {
                write!(f, "Runtime Error: Invalid Direction ID {}", id)
            }
            RuntimeError::InvalidVerbId(id) => write!(f, "RuntimeError: Invalid Verb ID {:?}", id),
            RuntimeError::NonExistentObject(id) => {
                write!(f, "Runtime Error: Object ID {:?} does not exist", id)
            }
            RuntimeError::DivisionByZero => write!(f, "Runtime Math Error: Division by zero"),
            RuntimeError::IndexOutOfBounds { index, length } => write!(
                f,
                "RuntimeError: Index out of bounds. The len is {} but the index is {}",
                length, index
            ),
        }
    }
}

impl std::error::Error for RuntimeError {}

pub const PLAYER_ID: ObjectId = ObjectId(0);
pub const SYSTEM_ID: ObjectId = ObjectId(1);

#[derive(Debug)]
pub struct VM<'b, 'a> {
    pub world: &'b mut WorldState<'a>,
    pub grammar: GreekEngine,
    pub registry: ActionRegistry,
    pub stack: Vec<Value>,
    pub call_stack: Vec<usize>,
    pub frame_stack: Vec<usize>,
    pub pc: usize,
    pub bp: usize,
    pub persona: Persona,
    pub globals: Vec<Value>,
    pub running: bool,
    pub output_buffer: String,
}

impl<'b, 'a> VM<'b, 'a> {
    pub fn new(world: &'b mut WorldState<'a>, registry: ActionRegistry) -> Self {
        Self {
            world,
            grammar: GreekEngine,
            registry,
            stack: Vec::new(),
            call_stack: Vec::new(),
            frame_stack: Vec::new(),
            pc: 0,
            bp: 0,
            running: false,
            persona: Persona::Singular,
            globals: Vec::new(),
            output_buffer: String::new(),
        }
    }

    // --- WorldState Delegation Facade ---
    pub fn get_text(&self, id: StringId) -> &str {
        self.world.get_text(id)
    }

    pub fn add_dynamic_string(&mut self, s: String) -> u32 {
        self.world.add_dynamic_string(s)
    }

    pub fn get_property_value(
        &self,
        obj_id: ObjectId,
        prop: Property,
    ) -> Result<Value, RuntimeError> {
        self.world.get_property_value(obj_id, prop)
    }

    pub fn set_property_value(
        &mut self,
        obj_id: ObjectId,
        prop: Property,
        value: Value,
    ) -> Result<(), RuntimeError> {
        self.world.set_property_value(obj_id, prop, value)
    }

    pub fn move_object(&mut self, obj_id: ObjectId, new_parent: Option<ObjectId>) {
        self.world.move_object(obj_id, new_parent);
    }
    pub fn is_truthy(&self, id: ObjectId, prop: Property) -> bool {
        self.world.is_truthy(id, prop)
    }

    pub fn get_obj_prop(&self, id: ObjectId, prop: Property) -> Option<ObjectId> {
        self.world.get_obj_prop(id, prop)
    }

    pub fn get_str_prop(&self, id: ObjectId, prop: Property) -> Option<StringId> {
        self.world.get_str_prop(id, prop)
    }

    pub fn get_int_prop(&self, id: ObjectId, prop: Property) -> Option<i32> {
        self.world.get_int_prop(id, prop)
    }

    // --- Linguistic Delegation Facade ---
    pub fn render_article(&self, obj_id: ObjectId, case: Case) -> Result<String, RuntimeError> {
        self.grammar.render_article(&self.world, obj_id, case)
    }

    pub fn render_name(&self, obj_id: ObjectId, case: Case) -> Result<String, RuntimeError> {
        self.grammar.render_name(&self.world, obj_id, case)
    }

    pub fn render_preposition(&self, obj_id: ObjectId, case: Case) -> Result<String, RuntimeError> {
        self.grammar.render_preposition(&self.world, obj_id, case)
    }

    pub fn print_resolved_noun(
        &mut self,
        obj_id: ObjectId,
        case: Case,
        adj_id: Option<AdjectiveId>,
        capitalize: bool,
    ) {
        let mut temp_buffer = String::new();
        self.grammar.print_resolved_noun(
            &self.world,
            &mut temp_buffer,
            obj_id,
            case,
            adj_id,
            capitalize,
        );
        self.output_buffer.push_str(&temp_buffer);
    }

    pub fn run(&mut self) -> Result<(), RuntimeError> {
        self.running = true;
        while self.running && self.pc < self.world.image.bytecode.len() {
            let op_code = &self.world.image.bytecode[self.pc];
            self.pc += 1;
            {
                let op_name = format!("{:?}", op_code);
                let stack_view = format_compact_stack(&self.stack);
                debug!(
                    target: "vm_trace",
                    "PC:{:04}  {:<26} | Stack: {}",
                    self.pc,
                    op_name,
                    stack_view
                )
            }
            match op_code {
                OpCode::Pop => {
                    self.stack.pop().ok_or(RuntimeError::StackUnderflow)?;
                }
                OpCode::Dup => {
                    let val = self
                        .stack
                        .last()
                        .ok_or(RuntimeError::StackUnderflow)?
                        .clone();
                    self.stack.push(val);
                }
                OpCode::PushNull => self.stack.push(Value::Null),
                OpCode::PushInt(val) => self.stack.push(Value::Int(*val)),
                OpCode::PushObj(id) => self.stack.push(Value::Object(*id)),
                OpCode::PushStr(id) => self.stack.push(Value::String(*id)),
                OpCode::GetLocal(slot) => {
                    let local_index = self.bp + slot;
                    if local_index >= self.stack.len() {
                        return Err(RuntimeError::StackUnderflow);
                    }
                    let val = self.stack[local_index].clone();
                    self.stack.push(val);
                }
                OpCode::GetGlobal(slot) => {
                    let val = self.globals.get(*slot).cloned().unwrap_or(Value::Null);
                    self.stack.push(val);
                }
                OpCode::SetGlobal(slot) => {
                    let val = self.stack.pop().ok_or(RuntimeError::StackUnderflow)?;
                    let idx = *slot;
                    if idx >= self.globals.len() {
                        self.globals.resize(idx + 1, Value::Null);
                    }
                    self.globals[idx] = val;
                }
                OpCode::SetLocal(slot) => {
                    let local_index = self.bp + slot;
                    if local_index >= self.stack.len() {
                        return Err(RuntimeError::StackUnderflow);
                    }
                    let val = self.stack.pop().ok_or(RuntimeError::StackUnderflow)?;
                    self.stack[local_index] = val;
                }
                OpCode::GetProp => {
                    let property = self.pop_property()?;
                    let o_id = self.pop_object()?;
                    let val = self.get_property_value(o_id, property)?;
                    self.stack.push(val);
                }
                OpCode::SetProp => {
                    let val = self.pop_value()?;
                    let property = self.pop_property()?;
                    let o_id = self.pop_object()?;
                    self.set_property_value(o_id, property, val.clone())?;
                    self.stack.push(val);
                }
                OpCode::MoveObj => {
                    let dest = self.pop_object()?;
                    let obj = self.pop_object()?;
                    self.move_object(obj, Some(dest));
                }
                OpCode::GetExit => {
                    let d = self.pop_int()?;
                    let rid = self.pop_object()?;
                    if let Some(dir) = Direction::from_repr(d) {
                        let prop = dir.to_property_id().unwrap();
                        let dest = self.get_property_value(rid, prop).unwrap_or(Value::Null);
                        self.stack.push(dest);
                    } else {
                        return Err(RuntimeError::InvalidDirectionId(d));
                    }
                }
                OpCode::Print => {
                    let val = self.pop_value()?;
                    match val {
                        Value::String(id) => {
                            let s = &self.world.image.string_table[id.0 as usize];
                            self.output_buffer.push_str(s);
                        }
                        Value::Int(n) => self.emit_output(&n.to_string()),
                        Value::Object(id) => self.emit_output(&format!("[Object ID: {:?}]", id)),
                        _ => {}
                    }
                }
                OpCode::PrintArt => {
                    let case = self.pop_case()?;
                    let o_id = self.pop_object()?;
                    let art_str = self.render_article(o_id, case)?;
                    self.emit_output(&art_str);
                }

                OpCode::PrintName => {
                    let case = self.pop_case()?;
                    let o_id = self.pop_object()?;
                    let name_str = self.render_name(o_id, case)?;
                    self.emit_output(&name_str);
                }

                OpCode::PrintPrep => {
                    let case = self.pop_case()?;
                    let o_id = self.pop_object()?;
                    let prep_str = self.render_preposition(o_id, case)?;
                    self.emit_output(&prep_str);
                }

                OpCode::PrintResolved => {
                    let case = self.pop_case()?;
                    let adj_val = self.pop_value()?;
                    let o_id = self.pop_object()?;
                    let adj_id = match adj_val {
                        Value::Int(aid) => Some(AdjectiveId(aid as u32)),
                        _ => None,
                    };
                    self.print_resolved_noun(o_id, case, adj_id, false);
                }

                OpCode::PrintVerb => {
                    let v_id = self.pop_int()?;
                    let verb = ActionType::from(VerbId(v_id as u32));
                    // .ok_or(RuntimeError::InvalidVerbId(VerbId(v_id as u32)))?;
                    let dynamic_verb = verb.conjugate(&self.persona, &self.registry).to_string();
                    self.emit_output(&dynamic_verb);
                }
                OpCode::Jump(addr) => {
                    self.pc = *addr as usize;
                }
                OpCode::Jumpz(addr) => {
                    let target_addr = *addr;
                    let cond = self.pop_value()?;
                    if cond.is_falsy() {
                        self.pc = target_addr as usize;
                    }
                }
                OpCode::Call(num_args) => {
                    let args = *num_args;
                    let addr = self.pop_int()?;
                    self.call_stack.push(self.pc);
                    self.frame_stack.push(self.bp);
                    self.bp = self.stack.len() - args;
                    self.pc = addr as usize;
                }
                OpCode::Return => {
                    self.stack.truncate(self.bp);
                    self.stack.push(Value::Null);
                    if let Some(old_bp) = self.frame_stack.pop() {
                        self.bp = old_bp;
                    }
                    if let Some(return_pc) = self.call_stack.pop() {
                        self.pc = return_pc;
                    }
                }
                OpCode::ReturnWithValue => {
                    let return_value = self.pop_value()?;
                    self.stack.truncate(self.bp);
                    self.stack.push(return_value);
                    if let Some(old_bp) = self.frame_stack.pop() {
                        self.bp = old_bp;
                    }
                    if let Some(return_pc) = self.call_stack.pop() {
                        self.pc = return_pc;
                    }
                }
                OpCode::Terminate => {
                    self.running = false;
                    break;
                }
                OpCode::Eq => {
                    let b = self.pop_value()?;
                    let a = self.pop_value()?;
                    let is_equal = match (&a, &b) {
                        (Value::Int(x), Value::Int(y)) => x == y,
                        (Value::Object(x), Value::Object(y)) => x == y,
                        (Value::String(x), Value::String(y)) => x == y,
                        (Value::List(x), Value::List(y)) => x == y,
                        (Value::Null, Value::Null) => true,
                        _ => false,
                    };
                    self.stack.push(Value::Int(if is_equal { 1 } else { 0 }));
                }
                OpCode::Lt => {
                    let b = self.pop_int()?;
                    let a = self.pop_int()?;
                    self.stack.push(Value::Int(if a < b { 1 } else { 0 }))
                }
                OpCode::Gt => {
                    let b = self.pop_int()?;
                    let a = self.pop_int()?;
                    self.stack.push(Value::Int(if a > b { 1 } else { 0 }))
                }
                OpCode::Add => {
                    let right = self.pop_value()?;
                    let left = self.pop_value()?;
                    match (left, right) {
                        (Value::Int(a), Value::Int(b)) => self.stack.push(Value::Int(a + b)),
                        (Value::String(idx_a), Value::String(idx_b)) => {
                            let combined = format!(
                                "{}{}",
                                self.world.image.string_table[idx_a.0 as usize],
                                self.world.image.string_table[idx_b.0 as usize]
                            );
                            let new_idx = StringId(self.add_dynamic_string(combined));
                            self.stack.push(Value::String(new_idx));
                        }
                        (_, r) => {
                            return Err(RuntimeError::TypeMismatch {
                                expected: "Addable variants".into(),
                                found: r,
                            });
                        }
                    };
                }
                OpCode::Sub => {
                    let b = self.pop_int()?;
                    let a = self.pop_int()?;
                    self.stack.push(Value::Int(a - b));
                }
                OpCode::Mul => {
                    let b = self.pop_int()?;
                    let a = self.pop_int()?;
                    self.stack.push(Value::Int(a * b));
                }
                OpCode::Div => {
                    let b = self.pop_int()?;
                    let a = self.pop_int()?;
                    if b == 0 {
                        return Err(RuntimeError::DivisionByZero);
                    }
                    self.stack.push(Value::Int(a / b));
                }
                OpCode::Neg => {
                    let n = self.pop_int()?;
                    self.stack.push(Value::Int(-n));
                }
                OpCode::Not => {
                    let val = self.pop_value()?;
                    self.stack
                        .push(Value::Int(if val.is_truthy() { 0 } else { 1 }));
                }
                OpCode::And => {
                    let b = self.pop_value()?;
                    let a = self.pop_value()?;
                    self.stack
                        .push(Value::Int(if a.is_truthy() && b.is_truthy() {
                            1
                        } else {
                            0
                        }));
                }
                OpCode::Or => {
                    let b = self.pop_value()?;
                    let a = self.pop_value()?;
                    self.stack
                        .push(Value::Int(if a.is_truthy() || b.is_truthy() {
                            1
                        } else {
                            0
                        }));
                }
                OpCode::BuildList(size) => {
                    let mut elements = Vec::new();
                    for _ in 0..*size {
                        let val = self.pop_value()?;
                        elements.push(val);
                    }
                    elements.reverse();
                    self.stack.push(Value::List(elements));
                }
                OpCode::IndexGet => {
                    let index_val = self.pop_value()?;
                    let list_val = self.pop_value()?;
                    match (list_val, index_val) {
                        (Value::List(list), Value::Int(idx)) => {
                            if idx < 0 || idx >= list.len() as i32 {
                                return Err(RuntimeError::IndexOutOfBounds {
                                    index: idx,
                                    length: list.len(),
                                });
                            }
                            self.stack.push(list[idx as usize].clone());
                        }
                        (other_val, _) => {
                            return Err(RuntimeError::TypeMismatch {
                                expected: "List".to_string(),
                                found: other_val,
                            });
                        }
                    }
                }
                OpCode::ListLen => {
                    let value = self.pop_value()?;
                    match value {
                        Value::List(list_vec) => {
                            self.stack.push(Value::Int(list_vec.len() as i32));
                        }
                        _ => {
                            return Err(RuntimeError::TypeMismatch {
                                expected: "List".to_string(),
                                found: value,
                            });
                        }
                    };
                }
            }
        }
        Ok(())
    }
    pub fn pop_value(&mut self) -> Result<Value, RuntimeError> {
        self.stack.pop().ok_or(RuntimeError::StackUnderflow)
    }
    pub fn pop_int(&mut self) -> Result<i32, RuntimeError> {
        match self.pop_value()? {
            Value::Int(n) => Ok(n),
            found => Err(RuntimeError::TypeMismatch {
                expected: "Int".into(),
                found,
            }),
        }
    }
    pub fn pop_object(&mut self) -> Result<ObjectId, RuntimeError> {
        match self.stack.pop().ok_or(RuntimeError::StackUnderflow)? {
            Value::Object(id) => Ok(id),
            other => Err(RuntimeError::TypeMismatch {
                expected: "Object".to_string(),
                found: other,
            }),
        }
    }
    pub fn pop_string_id(&mut self) -> Result<StringId, RuntimeError> {
        match self.stack.pop().ok_or(RuntimeError::StackUnderflow)? {
            Value::String(id) => Ok(id),
            other => Err(RuntimeError::TypeMismatch {
                expected: "StringId".to_string(),
                found: other,
            }),
        }
    }
    pub fn pop_property(&mut self) -> Result<Property, RuntimeError> {
        let p_id = self.pop_int()?;
        Property::from_repr(p_id).ok_or(RuntimeError::InvalidPropertyId(p_id))
    }
    pub fn pop_case(&mut self) -> Result<Case, RuntimeError> {
        let c_id = self.pop_int()?;
        Case::from_repr(c_id).ok_or(RuntimeError::InvalidCaseId(c_id))
    }

    pub fn emit_output(&mut self, text: &str) {
        self.output_buffer.push_str(text);
    }

    pub fn try_execute_script(
        &mut self,
        obj_id: ObjectId,
        verb: &ActionType,
        args: Vec<Value>,
    ) -> Result<bool, RuntimeError> {
        if let Some(obj) = self.world.image.objects.get(&obj_id) {
            if let Some(&script_addr) = obj.scripts.get(&VerbId::from(*verb)) {
                let saved_pc = self.pc;
                let saved_bp = self.bp;

                self.pc = script_addr;
                self.bp = self.stack.len();

                self.stack.push(Value::Object(obj_id));
                for arg in args {
                    self.stack.push(arg);
                }
                let result = self.run();
                self.stack.truncate(self.bp);

                self.pc = saved_pc;
                self.bp = saved_bp;
                result?;
                return Ok(true);
            }
        }
        if args.len() > 0 {
            self.stack.truncate(self.stack.len() - args.len());
        }
        Ok(false)
    }

    pub fn execute_command(&mut self, cmd: &Command) -> Result<ExecutionStatus, RuntimeError> {
        // Handle global & Target-Independed verbs first
        match cmd.verb {
            ActionType::Look if cmd.targets.is_empty() => {
                self.action_look_around();
                return Ok(ExecutionStatus::Success);
            }
            ActionType::Inventory => {
                self.action_inventory();
                return Ok(ExecutionStatus::Success);
            }
            ActionType::Go => {
                if let Some(Target::Direction(dir)) = cmd.targets.first() {
                    self.action_go(*dir);
                } else {
                    self.emit_output("Δεν μπορώ να πάω προς τα εκεί.\n");
                }
                return Ok(ExecutionStatus::Success);
            }
            ActionType::Talk => {
                // 1. Resolve conversation partner from indirect object
                let resolved_io = match &cmd.prep_target {
                    Target::Single(id) => Some(*id),
                    _ => None,
                };

                if let Some(npc_id) = resolved_io {
                    if self.is_in_scope(npc_id) {
                        let mut script_handled = false;

                        // 2. Map direct objects as topics if they exist
                        let mut topics = Vec::new();
                        for target in cmd.targets.iter() {
                            if let Target::Single(topic_id) = target {
                                if self.is_in_scope(*topic_id) {
                                    topics.push(*topic_id);
                                }
                            }
                        }

                        // 3. Execute script pass matching your script logic rules
                        if topics.is_empty() {
                            // "μιλα στο φρουρο" -> Arity 1 passing Null
                            if self.try_execute_script(npc_id, &cmd.verb, vec![Value::Null])? {
                                script_handled = true;
                            } else {
                                let _ = self.stack.pop();
                            }
                        } else {
                            // "μιλα στο φρουρο για το σπαθι"
                            for topic_id in topics {
                                if self.try_execute_script(
                                    npc_id,
                                    &cmd.verb,
                                    vec![Value::Object(topic_id)],
                                )? {
                                    script_handled = true;
                                } else {
                                    let _ = self.stack.pop();
                                }
                            }
                        }

                        if !script_handled {
                            self.action_talk(npc_id);
                        }
                    } else {
                        self.emit_output("Δεν βλέπω κάποιον τέτοιο εδώ.\n");
                    }
                } else {
                    self.emit_output("Σε ποιόν θες να μιλήσεις;\n");
                }
                return Ok(ExecutionStatus::Success);
            }
            _ => {}
        }

        // Target Dependency Check
        // Verbs below here require an item target
        if cmd.targets.is_empty() && cmd.verb != ActionType::Talk {
            self.emit_output(&format!(
                "Τι {} να {};\n",
                if let Persona::Singular = self.persona {
                    "θέλεις"
                } else {
                    "θέλετε"
                },
                cmd.verb.to_infinitive(&self.registry)
            ));
            return Ok(ExecutionStatus::Success);
        }
        // Process Inderect Objects (Prepositional Targets)
        let resolved_io = match &cmd.prep_target {
            Target::Single(id) => Some(*id),
            Target::Ambiguous(items) => {
                let local_candidates: Vec<ObjectId> = items
                    .iter()
                    .copied()
                    .filter(|&id| self.is_in_scope(id))
                    .collect();
                match local_candidates.len() {
                    0 => None,
                    1 => Some(local_candidates[0]),
                    _ => {
                        self.build_ambiguity_menu(&local_candidates, Case::Accusative);
                        return Ok(ExecutionStatus::SuspendedForAmbiguity {
                            candidates: local_candidates,
                        });
                    }
                }
            }
            Target::All(items) => items.first().copied(),
            _ => None,
        };
        // Process Direct Objects
        for target in cmd.targets.iter() {
            let (ids, is_plural_cmd) = match target {
                Target::Single(id) => {
                    if self.is_in_scope(*id) {
                        (vec![*id], false)
                    } else {
                        self.emit_output("Δεν βλέπω κάτι τέτοιο εδώ.\n");
                        (vec![], false)
                    }
                }
                Target::All(items) => {
                    let local_items: Vec<ObjectId> = items
                        .iter()
                        .copied()
                        .filter(|&id| self.is_in_scope(id))
                        .collect();
                    (local_items, true)
                }
                Target::Ambiguous(items) => {
                    let local_candidates: Vec<ObjectId> = items
                        .iter()
                        .copied()
                        .filter(|&id| self.is_in_scope(id))
                        .collect();
                    match local_candidates.len() {
                        0 => {
                            self.emit_output("Δεν βλέπω κάτι τέτοιο εδώ\n");
                            (vec![], false)
                        }
                        1 => (vec![local_candidates[0]], false),
                        _ => {
                            self.build_ambiguity_menu(&local_candidates, Case::Accusative);
                            return Ok(ExecutionStatus::SuspendedForAmbiguity {
                                candidates: local_candidates,
                            });
                        }
                    }
                }
                Target::Direction(_) => (vec![], false),
                Target::None => {
                    self.emit_output("Δεν βλέπω κάτι τέτοιο εδώ.\n");
                    (vec![], false)
                }
            };
            if ids.is_empty() {
                continue;
            }
            // Run custom scripts attached to items
            let mut remaining_ids = Vec::new();
            for &do_id in ids.iter() {
                if self.try_execute_script(do_id, &cmd.verb, vec![])? {
                    continue;
                }
                remaining_ids.push(do_id.clone());
            }
            if remaining_ids.is_empty() {
                continue;
            }

            // Native action routing
            match cmd.verb {
                ActionType::Take => self.action_take(remaining_ids, is_plural_cmd, false),
                ActionType::Drop => self.action_drop(remaining_ids, is_plural_cmd),
                ActionType::Put => {
                    if let Some(io_id) = resolved_io {
                        self.action_put_in(ids, io_id, is_plural_cmd);
                    } else {
                        let first_id = remaining_ids[0];
                        let case = if is_plural_cmd {
                            Case::PluralAccusative
                        } else {
                            Case::Accusative
                        };
                        self.emit_output(&format!(
                            "Πού {} να ",
                            if let Persona::Singular = self.persona {
                                "θέλεις"
                            } else {
                                "θέλετε"
                            }
                        ));
                        self.emit_output(&self.render_article(first_id, case)?);
                        self.emit_output(&format!(
                            "{};",
                            if let Persona::Singular = self.persona {
                                "βάλεις"
                            } else {
                                "βάλετε"
                            }
                        ));
                    }
                }
                ActionType::Unlock => {
                    let provided_key = match (&cmd.prep_role, &cmd.prep_target) {
                        (PrepRole::With, Target::Single(id)) => Some(*id),
                        _ => None,
                    };
                    ids.iter().for_each(|do_id| {
                        self.action_unlock(*do_id, provided_key, false);
                    });
                }
                ActionType::Open => self.action_open(remaining_ids, is_plural_cmd),
                ActionType::Custom(_) => {
                    if let Some(Target::Single(obj_id)) = cmd.targets.first() {
                        match self.try_execute_script(*obj_id, &cmd.verb, vec![]) {
                            Ok(true) => {}
                            Ok(false) => {
                                let inf_form = cmd.verb.to_infinitive(&self.registry);
                                self.emit_output(&format!(
                                    "Προσπαθείς να {} το αντικείμενο, αλλά δεν συμβαίνει κάτι.\n",
                                    inf_form,
                                ));
                            }
                            Err(e) => return Err(e),
                        }
                    } else {
                        self.emit_output("Πρέπει να προσδιορίσεις ένα αντικείμενο.\n");
                    }
                }
                _ => {
                    for do_id in ids {
                        match cmd.verb {
                            ActionType::Look => self.action_look(do_id),
                            _ => self.emit_output("Δεν μπορείτε να το κάνετε αυτό.\n"),
                        }
                    }
                }
            }
        }
        Ok(ExecutionStatus::Success)
    }
    pub fn is_held_by_player(&self, obj_id: ObjectId) -> bool {
        self.get_obj_prop(obj_id, Property::Location) == Some(PLAYER_ID)
    }
    pub fn verify_and_take(&mut self, obj_id: ObjectId) -> bool {
        if self.is_held_by_player(obj_id) {
            return true;
        }
        if self.is_in_scope(obj_id) {
            self.emit_output(&format!(
                "(Πρώτα {} ",
                ActionType::Take.conjugate(&self.persona, &self.registry)
            ));
            self.print_resolved_noun(obj_id, Case::Accusative, self.get_adj_id(obj_id), false);
            self.emit_output(")\n");
            self.action_take(vec![obj_id], false, true);
            return self.is_held_by_player(obj_id);
        }
        self.emit_output(&format!(
            "Δεν {} ",
            if let Persona::Singular = self.persona {
                "βλέπεις"
            } else {
                "βλέπετε"
            }
        ));
        self.print_resolved_noun(obj_id, Case::Accusative, self.get_adj_id(obj_id), false);
        self.emit_output(" εδώ.\n");
        false
    }
    pub fn print_state_is_closed(&mut self, obj_id: ObjectId) {
        let gender = &self.world.image.objects[&obj_id].gender;
        let state_word = match gender {
            Gender::Masculine => "κλειστός",
            Gender::Feminine => "κλειστή",
            Gender::Neuter => "κλειστό",
        };
        self.emit_output(&format!(" είναι {}.", state_word));
    }
    pub fn print_list(&mut self, ids: &Vec<ObjectId>, verb: ActionType) {
        if ids.is_empty() {
            return;
        }
        self.emit_output(&format!(
            "{} ",
            capitalise_first(verb.conjugate(&self.persona, &self.registry))
        ));
        for (i, &id) in ids.iter().enumerate() {
            if i > 0 {
                if i == ids.len() - 1 {
                    self.emit_output(" και ");
                } else {
                    self.emit_output(", ");
                }
            }
            self.print_resolved_noun(id, Case::Accusative, self.get_adj_id(id), false);
        }
        self.emit_output(".\n");
    }
    pub fn list_room_contents(&mut self, room_id: ObjectId) {
        let items: Vec<ObjectId> = self
            .world
            .image
            .objects
            .keys()
            .copied()
            .filter(|&id| {
                id != PLAYER_ID && self.get_obj_prop(id, Property::Location) == Some(room_id)
            })
            .collect();

        if !items.is_empty() {
            self.emit_output("\nΕδώ υπάρχει:\n");
            for id in items {
                self.emit_output("- ");
                self.print_resolved_noun(id, Case::Nominative, self.get_adj_id(id), false);
                self.emit_output("\n");
                if self.is_container_open(id) && self.has_capacity(id) {
                    self.list_sub_contents(id, 1);
                }
            }
        }
    }
    pub fn has_capacity(&self, obj_id: ObjectId) -> bool {
        self.get_int_prop(obj_id, Property::Capacity).is_some()
    }
    pub fn list_sub_contents(&mut self, parent_id: ObjectId, depth: usize) {
        let sub_items: Vec<ObjectId> = self
            .world
            .image
            .objects
            .keys()
            .copied()
            .filter(|&id| {
                id != PLAYER_ID && self.get_obj_prop(id, Property::Location) == Some(parent_id)
            })
            .collect();
        if sub_items.is_empty() {
            return;
        }
        self.emit_output(&format!("{}(μέσα στο οποίο υπάρχει:)\n", " ".repeat(depth)));
        for id in sub_items {
            self.emit_output(&format!("{} * ", " ".repeat(depth)));
            self.print_resolved_noun(id, Case::Nominative, self.get_adj_id(id), false);
            self.emit_output("\n");

            if self.is_container_open(id) && self.has_capacity(id) {
                self.list_sub_contents(id, depth + 1);
            }
        }
    }
    pub fn get_adj_id(&self, obj_id: ObjectId) -> Option<AdjectiveId> {
        self.get_int_prop(obj_id, Property::Adjective)
            .map(|id| AdjectiveId(id as u32))
    }
    pub fn is_in_scope(&self, obj_id: ObjectId) -> bool {
        let Some(player_loc) = self.get_obj_prop(PLAYER_ID, Property::Location) else {
            return false;
        };
        if obj_id == PLAYER_ID {
            return true;
        }
        let mut current_obj_id = obj_id;
        let mut depth = 0;
        const MAX_DEPTH: usize = 16;
        while let Some(parent_id) = self.get_obj_prop(current_obj_id, Property::Location) {
            // Cycle guard
            if depth > MAX_DEPTH {
                return false;
            }
            // Is it in the same room? Or is it in the player's hands?
            if parent_id == player_loc || parent_id == PLAYER_ID {
                return true;
            }

            // Check if the parent is a closed container
            // If it is, the child is hidden from scope
            if !self.is_container_open(parent_id) {
                return false;
            }
            current_obj_id = parent_id;
            depth += 1;
        }
        false
    }
    pub fn is_container_open(&self, container_id: ObjectId) -> bool {
        if !self.world.image.objects.contains_key(&container_id) {
            return true;
        }
        // If it's not openable (like a shelf or a desk), it can't be closed.
        if !self.is_truthy(container_id, Property::IsOpenable) {
            return true;
        }
        self.is_truthy(container_id, Property::IsOpen)
    }
    pub fn build_ambiguity_menu(&mut self, candidates: &[ObjectId], case: Case) {
        if candidates.is_empty() {
            return;
        }
        // Since all the candidates share the same noun word, they share the same gender
        let gender = self
            .world
            .image
            .objects
            .get(&candidates[0])
            .map(|obj| obj.gender)
            .unwrap_or(Gender::Neuter);
        let question_header = match gender {
            Gender::Masculine => "Ποιον από όλους εννοείς;\n",
            Gender::Feminine => "Ποια από όλες εννοείς;\n",
            Gender::Neuter => "Ποιό από όλα εννοείς;\n",
        };
        self.emit_output(question_header);
        for (i, id) in candidates.iter().enumerate() {
            self.emit_output(&format!("{}. ", i + 1));
            let final_adj = self
                .get_int_prop(*id, Property::Adjective)
                .map(|a| AdjectiveId(a as u32));
            let _ = self.print_resolved_noun(*id, case, final_adj, false);
            self.emit_output("\n");
        }
        self.emit_output(&format!(
            "(Δώστε αριθμό 1-{} ή 'α' για ακύρωση)\n",
            candidates.len()
        ));
    }

    pub fn print_runtime_crash_dump(&self, error: RuntimeError) {
        let program = &self.world.image.bytecode;
        eprintln!("\n==================================================");
        eprintln!("💥 ΚΡΙΣΙΜΟ ΣΦΑΛΜΑ ΕΚΤΕΛΕΣΗΣ (VM RUNTIME ERROR) 💥");
        eprintln!("==================================================");
        eprintln!("Αιτία σφάλματος : {}", error);
        eprintln!("Program Counter : {}", self.pc);

        // Because the PC was already advanced past the faulting instruction,
        // the source of the crash sits exactly at (pc - 1).
        if self.pc > 0 && self.pc <= program.len() {
            eprintln!("Ένοχη Εντολή   : {:?}", program[self.pc - 1]);
        }

        eprintln!("\n--- ΚΑΤΑΣΤΑΣΗ STACK (Top to Bottom) ---");
        if self.stack.is_empty() {
            eprintln!("  [Άδειο]");
        } else {
            for (idx, val) in self.stack.iter().enumerate().rev() {
                let marker = if idx == self.stack.len() - 1 {
                    " <-- TOP"
                } else {
                    ""
                };
                eprintln!("  [{:02}]: {:?}{}", idx, val, marker);
            }
        }

        eprintln!("\n--- ΔΕΔΟΜΕΝΑ ΠΛΑΙΣΙΟΥ (FRAME CONTEXT) ---");
        eprintln!("  Base Pointer (BP) : {}", self.bp);
        eprintln!("  Call Stack Depth  : {}", self.call_stack.len());
        if !self.call_stack.is_empty() {
            eprintln!(
                "  Διευθύνσεις Επιστροφής (Call Stack): {:?}",
                self.call_stack
            );
        }

        eprintln!("\n--- ΣΥΣΤΗΜΙΚΕΣ ΜΕΤΑΒΛΗΤΕΣ ---");
        eprintln!("  Turns: {}, Score: {}", self.world.turns, self.world.score);
        eprintln!("==================================================");
    }
}

#[cfg(test)]
mod vm_tests {
    use super::*;
    use std::collections::HashMap;

    fn create_test_image(program: Vec<OpCode>) -> GameImage {
        GameImage {
            bytecode: program,
            string_table: Vec::new(),
            objects: HashMap::new(),
            verbs: HashMap::new(),
            adjectives: HashMap::new(),
            adj_dict: HashMap::new(),
            noun_dict: HashMap::new(),
        }
    }
    #[test]
    fn test_vm_math_stack_operations() {
        let program = vec![
            OpCode::PushInt(10),
            OpCode::PushInt(20),
            OpCode::Add,
            OpCode::Terminate,
        ];

        let mut image = create_test_image(program);
        let mut world = WorldState::new(&mut image);
        let mut vm = VM::new(&mut world, ActionRegistry::new());
        vm.run()
            .expect("VM crashed prematurely during execution testing");

        assert_eq!(vm.stack.len(), 1);
        if let Value::Int(result) = vm.stack[0] {
            assert_eq!(result, 30);
        } else {
            panic!("Expected an integer result on the stack");
        }
    }

    #[test]
    fn test_vm_property_get_and_set() {
        let program = vec![
            OpCode::PushObj(SYSTEM_ID),
            OpCode::PushInt(Property::Score as i32),
            OpCode::PushInt(75),
            OpCode::SetProp,
            OpCode::PushObj(SYSTEM_ID),
            OpCode::PushInt(Property::Score as i32),
            OpCode::GetProp,
            OpCode::Terminate,
        ];

        let mut image = create_test_image(program);
        let mut world = WorldState::new(&mut image);
        let mut vm = VM::new(&mut world, ActionRegistry::new());
        vm.run()
            .expect("VM crashed prematurely during execution testing");

        if let Some(Value::Int(val)) = vm.stack.last() {
            assert_eq!(*val, 75);
        } else {
            panic!("GetProp failed to place property value back onto the stack");
        }
    }

    #[test]
    fn test_vm_linguistic_print_resolved_unwinding() {
        let program = vec![
            OpCode::PushObj(PLAYER_ID),
            OpCode::PushInt(-1),
            OpCode::PushInt(Case::Nominative as i32),
            OpCode::PrintResolved,
            OpCode::Terminate,
        ];

        let mut image = create_test_image(program);
        let mut world = WorldState::new(&mut image);
        let mut vm = VM::new(&mut world, ActionRegistry::new());

        vm.run()
            .expect("VM crashed prematurely during execution testing");

        assert!(
            vm.stack.is_empty(),
            "PrintResolved should have cleanly consumed all 3 layout parameters from the stack"
        );
    }

    #[test]
    fn test_vm_linguistic_article_unwinding() {
        let program = vec![
            OpCode::PushObj(ObjectId(2)),
            OpCode::PushInt(Case::Accusative as i32),
            OpCode::PrintArt,
            OpCode::Terminate,
        ];

        let mut image = create_test_image(program);
        image
            .objects
            .insert(ObjectId(2), GameObject::new(ObjectId(2), Gender::Feminine));

        let mut world = WorldState::new(&mut image);
        let mut vm = VM::new(&mut world, ActionRegistry::new());

        vm.run()
            .expect("VM crashed prematurely during execution testing");

        assert!(
            vm.stack.is_empty(),
            "PrintArt should have cleanly consumed its arguments from the stack"
        );
    }

    #[test]
    fn test_stack_underflow_safety() {
        let program = vec![OpCode::Pop, OpCode::Terminate];

        let mut image = create_test_image(program);
        let mut world = WorldState::new(&mut image);
        let mut vm = VM::new(&mut world, ActionRegistry::new());

        let result = vm.run();
        assert_eq!(result, Err(RuntimeError::StackUnderflow));
    }
}
