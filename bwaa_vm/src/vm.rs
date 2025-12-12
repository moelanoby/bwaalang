use bwaa_core::bytecode::{Chunk, OpCode};
use bwaa_core::value::Value;
use std::collections::HashMap;

use crate::gc::{Heap, Object};

pub struct VM {
    frames: Vec<CallFrame>,
    stack: Vec<Value>,
    globals: HashMap<String, Value>,
    global_names: Vec<String>,       // Indexed global names
    global_values: Vec<Value>,       // Indexed global values (cache)
    heap: Heap,
}

pub enum InterpretResult {
    Ok,
    CompileError,
    RuntimeError(String),
}

use std::rc::Rc;

struct CallFrame {
    chunk: Rc<Chunk>,
    ip: usize,
    stack_offset: usize,
}

impl CallFrame {
    fn new(chunk: Rc<Chunk>, stack_offset: usize) -> Self {
        Self { chunk, ip: 0, stack_offset }
    }
    
    fn read_byte(&mut self) -> u8 {
        // OPTIMIZATION: Unchecked access
        unsafe {
            let b = *self.chunk.code.get_unchecked(self.ip);
            self.ip += 1;
            b
        }
    }

    fn read_short(&mut self) -> u16 {
        let high = self.read_byte() as u16;
        let low = self.read_byte() as u16;
        (high << 8) | low
    }

    fn read_constant(&mut self) -> Value {
        let idx = self.read_short();
        // OPTIMIZATION: Unchecked constant access
        unsafe { self.chunk.constants.get_unchecked(idx as usize).clone() }
    }
    
    // read_string is problematic because CallFrame doesn't have access to Heap.
    // We should move this logic to VM or return the handle.
    fn read_string_handle(&mut self) -> usize {
        let val = self.read_constant();
        match val {
            Value::String(s) => s,
            _ => panic!("Expected string"),
        }
    }
}

impl VM {
    pub fn new(heap: Heap) -> Self {
        Self {
            frames: Vec::with_capacity(64),
            stack: Vec::with_capacity(1024 * 1024),
            globals: HashMap::new(),
            global_names: Vec::with_capacity(256),
            global_values: Vec::with_capacity(256),
            heap,
        }
    }

    pub fn interpret(&mut self, chunk: Chunk) -> InterpretResult {
        self.frames.push(CallFrame::new(Rc::new(chunk), 0));
        self.run()
    }

    fn run(&mut self) -> InterpretResult {
        loop {
            if self.frames.is_empty() {
                return InterpretResult::Ok;
            }
            
            let frame_idx = self.frames.len() - 1;
            
            let opcode: OpCode;
            {
                // OPTIMIZATION: Unchecked frame access
                let frame = unsafe { self.frames.get_unchecked_mut(frame_idx) };
                if frame.ip >= frame.chunk.code.len() {
                    self.frames.pop();
                    continue;
                }
                let byte = frame.read_byte();
                opcode = byte.into();
            }

            match opcode {
                OpCode::Return => {
                    let result = self.pop();
                    let frame = self.frames.pop().unwrap();
                    if self.frames.is_empty() {
                        return InterpretResult::Ok;
                    }
                    
                    self.stack.truncate(frame.stack_offset);
                    self.push(result);
                }
                OpCode::Call => {
                    let arg_count = unsafe { self.frames.get_unchecked_mut(frame_idx).read_byte() as usize };
                    let callee = self.peek(arg_count).clone();
                    match callee {
                        Value::Function(h) => {
                            let func = match self.heap.get(h) { Some(Object::Function(f)) => f.clone(), _ => panic!("Bad func handle") };
                            if arg_count != func.arity {
                                return InterpretResult::RuntimeError(format!("Expected {} arguments but got {}.", func.arity, arg_count));
                            }
                            let frame = CallFrame::new(func.chunk.clone(), self.stack.len() - arg_count - 1);
                            self.frames.push(frame);
                        }
                        _ => return InterpretResult::RuntimeError("Can only call functions.".to_string()),
                    }
                }
                OpCode::Constant => {
                    let constant = unsafe { self.frames.get_unchecked_mut(frame_idx).read_constant() };
                    self.push(constant);
                }
                OpCode::Add => {
                    let b = self.pop();
                    let a = self.pop();
                    match (a, b) {
                        // FAST PATH: SmallInt + SmallInt
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => {
                            // Check for overflow
                            if let Some(result) = a_val.checked_add(b_val) {
                                self.push(Value::SmallInt(result));
                            } else {
                                // Overflow: promote to BigInt
                                use num_bigint::BigInt;
                                let result = BigInt::from(a_val) + BigInt::from(b_val);
                                let handle = self.heap.alloc(Object::BigInt(result));
                                self.push(Value::Integer(handle));
                            }
                        }
                        (Value::Integer(h_a), Value::Integer(h_b)) => {
                            let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let res = self.heap.alloc(Object::BigInt(val_a + val_b));
                            self.push(Value::Integer(res));
                        }
                        (Value::Float(a), Value::Float(b)) => self.push(Value::Float(a + b)),
                        // Mixed SmallInt and BigInt
                        (Value::SmallInt(a_val), Value::Integer(h_b)) => {
                            use num_bigint::BigInt;
                            let val_a = BigInt::from(a_val);
                            let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let res = self.heap.alloc(Object::BigInt(val_a + val_b));
                            self.push(Value::Integer(res));
                        }
                        (Value::Integer(h_a), Value::SmallInt(b_val)) => {
                            use num_bigint::BigInt;
                            let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let val_b = BigInt::from(b_val);
                            let res = self.heap.alloc(Object::BigInt(val_a + val_b));
                            self.push(Value::Integer(res));
                        }
                        _ => return InterpretResult::RuntimeError("Operands must be numbers.".to_string()),
                    }
                }
                // ... (Other arithmetic ops omitted for brevity, but pop() is optimized)
                OpCode::Subtract => {
                    let b = self.pop();
                    let a = self.pop();
                    match (a, b) {
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => {
                            if let Some(result) = a_val.checked_sub(b_val) {
                                self.push(Value::SmallInt(result));
                            } else {
                                use num_bigint::BigInt;
                                let result = BigInt::from(a_val) - BigInt::from(b_val);
                                let handle = self.heap.alloc(Object::BigInt(result));
                                self.push(Value::Integer(handle));
                            }
                        }
                        (Value::Integer(h_a), Value::Integer(h_b)) => {
                            let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let res = self.heap.alloc(Object::BigInt(val_a - val_b));
                            self.push(Value::Integer(res));
                        }
                        (Value::Float(a), Value::Float(b)) => self.push(Value::Float(a - b)),
                        _ => return InterpretResult::RuntimeError("Operands must be numbers.".to_string()),
                    }
                }
                OpCode::Multiply => {
                    let b = self.pop();
                    let a = self.pop();
                    match (a, b) {
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => {
                            if let Some(result) = a_val.checked_mul(b_val) {
                                self.push(Value::SmallInt(result));
                            } else {
                                use num_bigint::BigInt;
                                let result = BigInt::from(a_val) * BigInt::from(b_val);
                                let handle = self.heap.alloc(Object::BigInt(result));
                                self.push(Value::Integer(handle));
                            }
                        }
                        (Value::Integer(h_a), Value::Integer(h_b)) => {
                            let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let res = self.heap.alloc(Object::BigInt(val_a * val_b));
                            self.push(Value::Integer(res));
                        }
                        (Value::Float(a), Value::Float(b)) => self.push(Value::Float(a * b)),
                        _ => return InterpretResult::RuntimeError("Operands must be numbers.".to_string()),
                    }
                }
                OpCode::Divide => {
                    let b = self.pop();
                    let a = self.pop();
                    match (a, b) {
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => {
                            if let Some(result) = a_val.checked_div(b_val) {
                                self.push(Value::SmallInt(result));
                            } else {
                                use num_bigint::BigInt;
                                let result = BigInt::from(a_val) / BigInt::from(b_val);
                                let handle = self.heap.alloc(Object::BigInt(result));
                                self.push(Value::Integer(handle));
                            }
                        }
                        (Value::Integer(h_a), Value::Integer(h_b)) => {
                            let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let res = self.heap.alloc(Object::BigInt(val_a / val_b));
                            self.push(Value::Integer(res));
                        }
                        (Value::Float(a), Value::Float(b)) => self.push(Value::Float(a / b)),
                        _ => return InterpretResult::RuntimeError("Operands must be numbers.".to_string()),
                    }
                }
                OpCode::Equal => {
                    let b = self.pop();
                    let a = self.pop();
                    // For handles, we might want value equality or reference equality.
                    // BigInts/Strings should probably be value equal.
                    // For now, let's just check strict equality of Value (which checks handle equality for heap objs)
                    // TODO: Implement deep equality lookup
                    self.push(Value::Boolean(a == b));
                }
                OpCode::Greater => {
                    let b = self.pop();
                    let a = self.pop();
                    match (a, b) {
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => {
                            self.push(Value::Boolean(a_val > b_val));
                        }
                        (Value::Integer(h_a), Value::Integer(h_b)) => {
                             let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v, _ => panic!("Bad handle") };
                             let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v, _ => panic!("Bad handle") };
                             self.push(Value::Boolean(val_a > val_b));
                        }
                        (Value::Float(a), Value::Float(b)) => self.push(Value::Boolean(a > b)),
                        _ => return InterpretResult::RuntimeError("Operands must be numbers.".to_string()),
                    }
                }
                OpCode::Less => {
                    let b = self.pop();
                    let a = self.pop();
                    match (a, b) {
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => {
                            self.push(Value::Boolean(a_val < b_val));
                        }
                        (Value::Integer(h_a), Value::Integer(h_b)) => {
                             let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v, _ => panic!("Bad handle") };
                             let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v, _ => panic!("Bad handle") };
                             self.push(Value::Boolean(val_a < val_b));
                        }
                        (Value::Float(a), Value::Float(b)) => self.push(Value::Boolean(a < b)),
                        _ => return InterpretResult::RuntimeError("Operands must be numbers.".to_string()),
                    }
                }
                OpCode::Not => {
                    let val = self.pop();
                    match val {
                        Value::Boolean(b) => self.push(Value::Boolean(!b)),
                        Value::Null => self.push(Value::Boolean(true)),
                        _ => self.push(Value::Boolean(false)), // Everything else is true-ish
                    }
                }
                OpCode::Print => {
                    let val = self.pop();
                    match val {
                        Value::SmallInt(i) => println!("{}", i),
                        Value::Integer(h) => {
                            if let Some(Object::BigInt(v)) = self.heap.get(h) { println!("{}", v); }
                        }
                        Value::String(h) => {
                            if let Some(Object::String(s)) = self.heap.get(h) { println!("{}", s); }
                        }
                        Value::Function(h) => {
                             if let Some(Object::Function(f)) = self.heap.get(h) { println!("<fn {}>", f.name); }
                        }
                        _ => println!("{:?}", val),
                    }
                }
                OpCode::Pop => {
                    self.pop();
                }
                OpCode::GetGlobal => {
                    let name_handle = unsafe { self.frames.get_unchecked_mut(frame_idx).read_string_handle() };
                    let name = match self.heap.get(name_handle) { Some(Object::String(s)) => s.clone(), _ => panic!("Bad string handle") };
                    match self.globals.get(&name) {
                        Some(val) => {
                            let v = val.clone();
                            self.push(v);
                        }
                        None => return InterpretResult::RuntimeError(format!("Undefined variable '{}'.", name)),
                    }
                }
                OpCode::SetGlobal => {
                    let name_handle = unsafe { self.frames.get_unchecked_mut(frame_idx).read_string_handle() };
                    let name = match self.heap.get(name_handle) { Some(Object::String(s)) => s.clone(), _ => panic!("Bad string handle") };
                    let val = self.peek(0).clone();
                    self.globals.insert(name, val);
                }
                OpCode::GetLocal => {
                    let slot = unsafe { self.frames.get_unchecked_mut(frame_idx).read_byte() as usize };
                    let offset = unsafe { self.frames.get_unchecked(frame_idx).stack_offset };
                    let val = unsafe { self.stack.get_unchecked(offset + slot).clone() };
                    self.push(val);
                }
                OpCode::SetLocal => {
                    let slot = unsafe { self.frames.get_unchecked_mut(frame_idx).read_byte() as usize };
                    let offset = unsafe { self.frames.get_unchecked(frame_idx).stack_offset };
                    let val = self.peek(0).clone();
                    unsafe { *self.stack.get_unchecked_mut(offset + slot) = val };
                }
                // FAST LOCAL ACCESS - no byte read needed
                OpCode::GetLocal0 => {
                    let offset = unsafe { self.frames.get_unchecked(frame_idx).stack_offset };
                    let val = unsafe { self.stack.get_unchecked(offset).clone() };
                    self.push(val);
                }
                OpCode::GetLocal1 => {
                    let offset = unsafe { self.frames.get_unchecked(frame_idx).stack_offset };
                    let val = unsafe { self.stack.get_unchecked(offset + 1).clone() };
                    self.push(val);
                }
                OpCode::GetLocal2 => {
                    let offset = unsafe { self.frames.get_unchecked(frame_idx).stack_offset };
                    let val = unsafe { self.stack.get_unchecked(offset + 2).clone() };
                    self.push(val);
                }
                OpCode::Modulo => {
                    let b = self.pop();
                    let a = self.pop();
                    match (a, b) {
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => {
                            if b_val != 0 {
                                self.push(Value::SmallInt(a_val % b_val));
                            } else {
                                return InterpretResult::RuntimeError("Division by zero.".to_string());
                            }
                        }
                        (Value::Integer(h_a), Value::Integer(h_b)) => {
                            let val_a = match self.heap.get(h_a) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let val_b = match self.heap.get(h_b) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let res = self.heap.alloc(Object::BigInt(val_a % val_b));
                            self.push(Value::Integer(res));
                        }
                        (Value::Float(a), Value::Float(b)) => self.push(Value::Float(a % b)),
                        _ => return InterpretResult::RuntimeError("Operands must be numbers.".to_string()),
                    }
                }
                OpCode::Negate => {
                    let val = self.pop();
                    match val {
                        Value::SmallInt(i) => self.push(Value::SmallInt(-i)),
                        Value::Float(f) => self.push(Value::Float(-f)),
                        Value::Integer(h) => {
                            let v = match self.heap.get(h) { Some(Object::BigInt(v)) => v.clone(), _ => panic!("Bad handle") };
                            let res = self.heap.alloc(Object::BigInt(-v));
                            self.push(Value::Integer(res));
                        }
                        _ => return InterpretResult::RuntimeError("Operand must be a number.".to_string()),
                    }
                }
                OpCode::And => {
                    let b = self.pop();
                    let a = self.pop();
                    // Short-circuit: if a is falsey, result is a; otherwise result is b
                    if self.is_falsey(&a) {
                        self.push(a);
                    } else {
                        self.push(b);
                    }
                }
                OpCode::Or => {
                    let b = self.pop();
                    let a = self.pop();
                    // Short-circuit: if a is truthy, result is a; otherwise result is b
                    if !self.is_falsey(&a) {
                        self.push(a);
                    } else {
                        self.push(b);
                    }
                }
                OpCode::JumpIfFalse => {
                    let offset = unsafe { self.frames.get_unchecked_mut(frame_idx).read_short() };
                    if self.is_falsey(self.peek(0)) {
                        unsafe { self.frames.get_unchecked_mut(frame_idx).ip += offset as usize };
                    }
                }
                OpCode::Jump => {
                    let offset = unsafe { self.frames.get_unchecked_mut(frame_idx).read_short() };
                    unsafe { self.frames.get_unchecked_mut(frame_idx).ip += offset as usize };
                }
                OpCode::Loop => {
                    let offset = unsafe { self.frames.get_unchecked_mut(frame_idx).read_short() };
                    unsafe { self.frames.get_unchecked_mut(frame_idx).ip -= offset as usize };
                }
                // FUSED OPCODES for tight loops (huge speedup)
                OpCode::IncLocal => {
                    let slot = unsafe { self.frames.get_unchecked_mut(frame_idx).read_byte() as usize };
                    let offset = unsafe { self.frames.get_unchecked(frame_idx).stack_offset };
                    let val = unsafe { self.stack.get_unchecked_mut(offset + slot) };
                    match val {
                        Value::SmallInt(i) => *i += 1,
                        _ => {}
                    }
                }
                OpCode::AddSmallConst => {
                    let constant = unsafe { self.frames.get_unchecked_mut(frame_idx).read_byte() as i8 };
                    let val = self.pop();
                    match val {
                        Value::SmallInt(i) => self.push(Value::SmallInt(i + constant as i32)),
                        _ => self.push(val),
                    }
                }
                OpCode::LessJumpIfFalse => {
                    let offset = unsafe { self.frames.get_unchecked_mut(frame_idx).read_short() };
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (a, b) {
                        (Value::SmallInt(a_val), Value::SmallInt(b_val)) => a_val < b_val,
                        _ => false,
                    };
                    if !result {
                        unsafe { self.frames.get_unchecked_mut(frame_idx).ip += offset as usize };
                    }
                }
                OpCode::LoopCounter => {
                    // Fused: read slot, read limit, read jump_offset
                    // If local[slot] < limit: increment and continue; else: jump
                    let slot = unsafe { self.frames.get_unchecked_mut(frame_idx).read_byte() as usize };
                    let limit = unsafe { self.frames.get_unchecked_mut(frame_idx).read_byte() as i32 };
                    let jump_offset = unsafe { self.frames.get_unchecked_mut(frame_idx).read_short() };
                    
                    let offset = unsafe { self.frames.get_unchecked(frame_idx).stack_offset };
                    let counter = unsafe { self.stack.get_unchecked_mut(offset + slot) };
                    
                    if let Value::SmallInt(i) = counter {
                        if *i < limit {
                            *i += 1;
                            // Continue loop (don't jump)
                        } else {
                            // Exit loop
                            unsafe { self.frames.get_unchecked_mut(frame_idx).ip += jump_offset as usize };
                        }
                    }
                }
            }
        }
    }

    fn push(&mut self, value: Value) {
        self.stack.push(value);
        // TODO: Check max_alloc
    }

    fn pop(&mut self) -> Value {
        // OPTIMIZATION: Unchecked pop
        unsafe { self.stack.pop().unwrap_unchecked() }
    }
    
    fn peek(&self, distance: usize) -> &Value {
        // OPTIMIZATION: Unchecked peek
        unsafe { self.stack.get_unchecked(self.stack.len() - 1 - distance) }
    }
    
    fn is_falsey(&self, value: &Value) -> bool {
        match value {
            Value::Null => true,
            Value::Boolean(b) => !b,
            _ => false,
        }
    }
}
