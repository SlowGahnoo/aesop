use serde::{Serialize, Deserialize};
use crate::vm::types::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OpCode {
    // stack operations
    Pop,
    Dup,
    PushNull,
    PushInt(i32),
    PushObj(ObjectId),
    PushStr(StringId),

    // world state and navigation
    GetProp, // Pop PropID, Pop ObjId -> Push Value
    SetProp, // Pop Value, Pop PropID, Pop ObjID -> (None)
    MoveObj, // Pop DestID, Pop ObjID
    GetExit, // Pop DirID. Pop RoomID, Push DestID or Null
    GetLocal(usize),
    SetLocal(usize),
    GetGlobal(usize),
    SetGlobal(usize),
    // Greek linguistic rendering
    Print,         // Pop top of stack and print (String, Int or Null)
    PrintArt,      // Pop Case, Pop ObjID, Print appropriate article
    PrintName,     // Pop Case, Pop ObjID, Print noun
    PrintResolved, // Pop Case, Pop AdjID (or Null), Pop ObjID, Print full phrase
    PrintPrep,     // Pop Case, Pop ObjID, print preposition
    PrintVerb,     // Param: Verb. Print conjugated form based on Persona

    // Flow control
    Jump(i32),
    Jumpz(i32),
    Call(usize),   // Pop Destination Address -> Jump to it after saving current Program Counter
    Return, // Pop saved IP from call stack -> Jump back
    ReturnWithValue,
    Terminate,
    BuildList(u32), // Pops N elements from the stack and creates an array
    IndexGet,       // Pop Index, Pop List, Push list[i] back to the stack
    ListLen,
    // Arithmetic
    Eq,
    Lt,
    Gt,
    Add,
    Sub,
    Mul,
    Div,
    Not,
    And,
    Or,
    Neg,
}
