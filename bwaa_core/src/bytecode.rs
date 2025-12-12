#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum OpCode {
    Return,
    Constant, // Followed by 2 bytes index
    
    // Arithmetic
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,   // NEW: modulo operator
    Negate,   // NEW: unary negation
    
    // Comparison
    Equal,
    Greater,
    Less,
    Not,
    
    // Logical (short-circuit)
    And,      // NEW: short-circuit AND
    Or,       // NEW: short-circuit OR
    
    // Control Flow
    Jump,        // Followed by 2 bytes offset
    JumpIfFalse, // Followed by 2 bytes offset
    Loop,        // Followed by 2 bytes offset
    Call,        // Followed by 1 byte arg count
    
    // Variables
    GetGlobal,   // Followed by 2 bytes index
    SetGlobal,   // Followed by 2 bytes index
    GetLocal,    // Followed by 1 byte index
    SetLocal,    // Followed by 1 byte index
    GetLocal0,   // NEW: fast access to local slot 0
    GetLocal1,   // NEW: fast access to local slot 1
    GetLocal2,   // NEW: fast access to local slot 2
    
    // Fused loop opcodes (huge speedup for tight loops)
    IncLocal,        // Increment local by 1: slot index follows
    AddSmallConst,   // Add small constant to TOS: i8 follows
    LessJumpIfFalse, // Compare less and jump: compares TOS-1 < TOS, jumps if false
    LoopCounter,     // Optimized loop: slot, limit, jump_offset (all-in-one)
    
    // Stack
    Pop,
    Print,
}

impl From<u8> for OpCode {
    fn from(v: u8) -> Self {
        unsafe { std::mem::transmute(v) }
    }
}

use crate::value::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub code: Vec<u8>,
    pub constants: Vec<Value>,
    pub lines: Vec<usize>,
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            code: Vec::new(),
            constants: Vec::new(),
            lines: Vec::new(),
        }
    }

    pub fn write(&mut self, byte: u8, line: usize) {
        self.code.push(byte);
        self.lines.push(line);
    }

    pub fn add_constant(&mut self, value: Value) -> u16 {
        self.constants.push(value);
        (self.constants.len() - 1) as u16
    }
}
