use bwaa_core::bytecode::{Chunk, OpCode};
use bwaa_core::value::Value;
use bwaa_parser::ast::{Program, Statement, Expression, LiteralValue};
use bwaa_parser::token::{Token, TokenType};

#[derive(Debug, Clone)]
struct Local<'a> {
    name: Token<'a>,
    depth: i32,
}

use bwaa_vm::gc::{Heap, Object};

pub struct Compiler<'a, 'b> {
    pub chunk: Chunk,
    pub heap: &'a mut Heap,
    locals: Vec<Local<'b>>,
    scope_depth: i32,
}

impl<'a, 'b> Compiler<'a, 'b> {
    pub fn new(heap: &'a mut Heap) -> Self {
        Self {
            chunk: Chunk::new(),
            heap,
            locals: Vec::new(),
            scope_depth: 0,
        }
    }

    pub fn compile(mut self, program: Program<'b>) -> Result<Chunk, String> {
        for stmt in program.statements {
            self.compile_statement(stmt)?;
        }
        self.emit_constant(Value::Null); // Implicit return value
        self.emit_byte(OpCode::Return as u8, 0); // End of script
        Ok(self.chunk)
    }

    fn compile_statement(&mut self, stmt: Statement<'b>) -> Result<(), String> {
        match stmt {
            Statement::Expression(expr) => {
                self.compile_expression(expr)?;
                self.emit_byte(OpCode::Pop as u8, 0);
            }
            Statement::Var { name, initializer } => {
                if let Some(init) = initializer {
                    self.compile_expression(init)?;
                } else {
                    self.emit_constant(Value::Null);
                }
                
                if self.scope_depth > 0 {
                    self.add_local(name);
                } else {
                    let name_val = self.make_string(name.lexeme.to_string());
                    let name_idx = self.chunk.add_constant(name_val);
                    self.emit_byte(OpCode::SetGlobal as u8, 0);
                    self.emit_short(name_idx, 0);
                    // SetGlobal leaves value on stack? No, SetGlobal usually pops?
                    // My VM SetGlobal: "let val = self.peek(0).clone(); self.globals.insert(name, val);"
                    // It peeks, so value remains.
                    // So we need to Pop it?
                    // "Expression statements" pop.
                    // "Var declaration" usually consumes the value.
                    // If SetGlobal peeks, we need to Pop after SetGlobal.
                    self.emit_byte(OpCode::Pop as u8, 0);
                }
            }
            Statement::Print { expression } => {
                self.compile_expression(expression)?;
                self.emit_byte(OpCode::Print as u8, 0);
            }
            Statement::Conditional { condition, then_branch, otherwise_branch } => {
                self.compile_expression(condition)?;
                
                let then_jump = self.emit_jump(OpCode::JumpIfFalse);
                
                self.emit_byte(OpCode::Pop as u8, 0); // Pop condition result if true
                
                for s in then_branch {
                    self.compile_statement(s)?;
                }
                
                if let Some(otherwise_stmts) = otherwise_branch {
                    let else_jump = self.emit_jump(OpCode::Jump);
                    self.patch_jump(then_jump);
                    self.emit_byte(OpCode::Pop as u8, 0); // Pop condition for otherwise
                    
                    for s in otherwise_stmts {
                        self.compile_statement(s)?;
                    }
                    
                    self.patch_jump(else_jump);
                } else {
                    self.patch_jump(then_jump);
                    self.emit_byte(OpCode::Pop as u8, 0);
                }
            }
            Statement::While { condition, body } => {
                let loop_start = self.chunk.code.len();
                self.compile_expression(condition)?;
                
                let exit_jump = self.emit_jump(OpCode::JumpIfFalse);
                self.emit_byte(OpCode::Pop as u8, 0); // Pop condition
                
                for s in body {
                    self.compile_statement(s)?;
                }
                
                self.emit_loop(loop_start);
                self.patch_jump(exit_jump);
                self.emit_byte(OpCode::Pop as u8, 0);
            }
            Statement::For { init, condition, increment, body } => {
                self.begin_scope();
                
                // Initializer
                if let Some(init_stmt) = init {
                    self.compile_statement(*init_stmt)?;
                }
                
                let loop_start = self.chunk.code.len();
                
                // Condition
                let exit_jump = if let Some(cond) = condition {
                    self.compile_expression(cond)?;
                    let jump = self.emit_jump(OpCode::JumpIfFalse);
                    self.emit_byte(OpCode::Pop as u8, 0);
                    Some(jump)
                } else {
                    None
                };
                
                // Body
                for s in body {
                    self.compile_statement(s)?;
                }
                
                // Increment
                if let Some(inc) = increment {
                    self.compile_expression(inc)?;
                    self.emit_byte(OpCode::Pop as u8, 0);
                }
                
                self.emit_loop(loop_start);
                
                if let Some(jump) = exit_jump {
                    self.patch_jump(jump);
                    self.emit_byte(OpCode::Pop as u8, 0);
                }
                
                self.end_scope();
            }
            Statement::Block(stmts) => {
                self.begin_scope();
                for s in stmts {
                    self.compile_statement(s)?;
                }
                self.end_scope();
            }
            Statement::Function { name, params, body } => {
                let mut func_compiler = Compiler::new(self.heap);
                
                // Add params as locals
                // Note: In a real VM, the function object itself is usually local 0 (for recursion/methods).
                // Here, let's just add params.
                // Wait, if I don't reserve slot 0, indices might be off if VM expects call frame to start with args.
                // Standard stack frame: [func, arg1, arg2, ...]
                // So local 0 is func, local 1 is arg1.
                // I need to add a dummy local for the function itself.
                func_compiler.locals.push(Local { name: name.clone(), depth: 0 }); // Slot 0
                
                for param in params.iter() {
                    func_compiler.scope_depth = 1; // Params are in scope
                    func_compiler.add_local(param.clone());
                }
                
                for s in body {
                    func_compiler.compile_statement(s)?;
                }
                // Implicit return
                func_compiler.emit_constant(Value::Null);
                func_compiler.emit_byte(OpCode::Return as u8, 0);
                
                let function = bwaa_core::value::Function {
                    name: name.lexeme.to_string(),
                    chunk: std::rc::Rc::new(func_compiler.chunk),
                    arity: params.len(),
                };
                
                // Allocate function in heap
                let func_handle = self.heap.alloc(Object::Function(function));
                let func_val = Value::Function(func_handle);
                let idx = self.chunk.add_constant(func_val);
                self.emit_byte(OpCode::Constant as u8, 0);
                self.emit_short(idx, 0);
                
                let name_val = self.make_string(name.lexeme.to_string());
                let name_idx = self.chunk.add_constant(name_val);
                self.emit_byte(OpCode::SetGlobal as u8, 0);
                self.emit_short(name_idx, 0);
            }
            Statement::Return { keyword: _, value } => {
                if let Some(expr) = value {
                    self.compile_expression(expr)?;
                } else {
                    self.emit_constant(Value::Null);
                }
                self.emit_byte(OpCode::Return as u8, 0);
            }
            _ => return Err("Not implemented yet".to_string()),
        }
        Ok(())
    }
    
    fn compile_call(&mut self, callee: Expression<'b>, arguments: Vec<Expression<'b>>) -> Result<(), String> {
        self.compile_expression(callee)?;
        let arg_count = arguments.len();
        for arg in arguments {
            self.compile_expression(arg)?;
        }
        self.emit_byte(OpCode::Call as u8, 0);
        self.emit_byte(arg_count as u8, 0);
        Ok(())
    }

    fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn end_scope(&mut self) {
        self.scope_depth -= 1;
        while let Some(local) = self.locals.last() {
            if local.depth > self.scope_depth {
                self.emit_byte(OpCode::Pop as u8, 0);
                self.locals.pop();
            } else {
                break;
            }
        }
    }

    fn add_local(&mut self, name: Token<'b>) {
        self.locals.push(Local {
            name,
            depth: self.scope_depth,
        });
    }

    fn resolve_local(&self, name: &Token<'b>) -> Option<u8> {
        for (i, local) in self.locals.iter().enumerate().rev() {
            if local.name.lexeme == name.lexeme {
                return Some(i as u8);
            }
        }
        None
    }

    fn compile_expression(&mut self, expr: Expression<'b>) -> Result<(), String> {
        match expr {
            Expression::Literal(val) => {
                match val {
                    LiteralValue::Integer(i) => {
                        let v = self.make_integer(i);
                        self.emit_constant(v);
                    }
                    LiteralValue::Float(f) => self.emit_constant(Value::Float(f)),
                    LiteralValue::String(s) => {
                        let v = self.make_string(s);
                        self.emit_constant(v);
                    }
                    LiteralValue::Boolean(b) => self.emit_constant(Value::Boolean(b)),
                    LiteralValue::Null => self.emit_constant(Value::Null),
                }
            }
            Expression::Binary { left, operator, right } => {
                // Try to constant-fold if both operands are literals
                if let (Expression::Literal(l), Expression::Literal(r)) = (&*left, &*right) {
                    if let Some(folded) = self.try_fold_constants(l, &operator.token_type, r) {
                        match folded {
                            LiteralValue::Integer(i) => {
                                let v = self.make_integer(i);
                                self.emit_constant(v);
                            }
                            LiteralValue::Float(f) => self.emit_constant(Value::Float(f)),
                            LiteralValue::Boolean(b) => self.emit_constant(Value::Boolean(b)),
                            _ => {
                                // Fall back to normal binary compilation
                                self.compile_expression(*left)?;
                                self.compile_expression(*right)?;
                                self.emit_binary_op(operator.token_type);
                            }
                        }
                        return Ok(());
                    }
                }
                
                self.compile_expression(*left)?;
                self.compile_expression(*right)?;
                self.emit_binary_op(operator.token_type);
            }
            Expression::Variable(name) => {
                if let Some(idx) = self.resolve_local(&name) {
                    self.emit_byte(OpCode::GetLocal as u8, 0);
                    self.emit_byte(idx, 0);
                } else {
                    let name_val = self.make_string(name.lexeme.to_string());
                    let name_idx = self.chunk.add_constant(name_val);
                    self.emit_byte(OpCode::GetGlobal as u8, 0);
                    self.emit_short(name_idx, 0);
                }
            }
            Expression::Assign { name, value } => {
                self.compile_expression(*value)?;
                if let Some(idx) = self.resolve_local(&name) {
                    self.emit_byte(OpCode::SetLocal as u8, 0);
                    self.emit_byte(idx, 0);
                } else {
                    let name_val = self.make_string(name.lexeme.to_string());
                    let name_idx = self.chunk.add_constant(name_val);
                    self.emit_byte(OpCode::SetGlobal as u8, 0);
                    self.emit_short(name_idx, 0);
                }
            }
            Expression::Call { callee, paren: _, arguments } => {
                self.compile_call(*callee, arguments)?;
            }
            _ => return Err("Expr not implemented".to_string()),
        }
        Ok(())
    }

    fn emit_byte(&mut self, byte: u8, line: usize) {
        self.chunk.write(byte, line);
    }
    
    fn emit_short(&mut self, value: u16, line: usize) {
        self.emit_byte(((value >> 8) & 0xff) as u8, line);
        self.emit_byte((value & 0xff) as u8, line);
    }

    fn emit_constant(&mut self, value: Value) {
        let idx = self.chunk.add_constant(value);
        self.emit_byte(OpCode::Constant as u8, 0);
        self.emit_short(idx, 0);
    }
    
    // Helper to create string constant
    fn make_string(&mut self, s: String) -> Value {
        let handle = self.heap.alloc(Object::String(s));
        Value::String(handle)
    }
    
    
    fn make_integer(&mut self, i: num_bigint::BigInt) -> Value {
        use num_traits::ToPrimitive;
        // Optimize: use SmallInt for values that fit in i32
        if let Some(small) = i.to_i32() {
            Value::SmallInt(small)
        } else {
            let handle = self.heap.alloc(Object::BigInt(i));
            Value::Integer(handle)
        }
    }
    
    fn emit_jump(&mut self, instruction: OpCode) -> usize {
        self.emit_byte(instruction as u8, 0);
        self.emit_byte(0xff, 0);
        self.emit_byte(0xff, 0);
        self.chunk.code.len() - 2
    }
    
    fn patch_jump(&mut self, offset: usize) {
        let jump = self.chunk.code.len() - offset - 2;
        if jump > u16::MAX as usize {
            // Error: Too much code to jump over
        }
        self.chunk.code[offset] = ((jump >> 8) & 0xff) as u8;
        self.chunk.code[offset + 1] = (jump & 0xff) as u8;
    }
    
    
    fn try_fold_constants(&self, left: &LiteralValue, op: &TokenType, right: &LiteralValue) -> Option<LiteralValue> {
        use num_traits::ToPrimitive;
        
        match (left, right) {
            (LiteralValue::Float(l), LiteralValue::Float(r)) => {
                let result = match op {
                    TokenType::Plus => l + r,
                    TokenType::Minus => l - r,
                    TokenType::Star => l * r,
                    TokenType::Slash => l / r,
                    _ => return None,
                };
                Some(LiteralValue::Float(result))
            }
            (LiteralValue::Integer(l), LiteralValue::Integer(r)) => {
                let result = match op {
                    TokenType::Plus => l + r,
                    TokenType::Minus => l - r,
                    TokenType::Star => l * r,
                    TokenType::Slash => l / r,
                    TokenType::EqualEqual => return Some(LiteralValue::Boolean(l == r)),
                    TokenType::BangEqual => return Some(LiteralValue::Boolean(l != r)),
                    TokenType::Greater => return Some(LiteralValue::Boolean(l > r)),
                    TokenType::GreaterEqual => return Some(LiteralValue::Boolean(l >= r)),
                    TokenType::Less => return Some(LiteralValue::Boolean(l < r)),
                    TokenType::LessEqual => return Some(LiteralValue::Boolean(l <= r)),
                    _ => return None,
                };
                Some(LiteralValue::Integer(result))
            }
            _ => None,
        }
    }
    
    fn emit_binary_op(&mut self, op: TokenType) {
        match op {
            TokenType::Plus => self.emit_byte(OpCode::Add as u8, 0),
            TokenType::Minus => self.emit_byte(OpCode::Subtract as u8, 0),
            TokenType::Star => self.emit_byte(OpCode::Multiply as u8, 0),
            TokenType::Slash => self.emit_byte(OpCode::Divide as u8, 0),
            TokenType::Percent => self.emit_byte(OpCode::Modulo as u8, 0),
            TokenType::And => self.emit_byte(OpCode::And as u8, 0),
            TokenType::Or => self.emit_byte(OpCode::Or as u8, 0),
            TokenType::EqualEqual => self.emit_byte(OpCode::Equal as u8, 0),
            TokenType::BangEqual => {
                self.emit_byte(OpCode::Equal as u8, 0);
                self.emit_byte(OpCode::Not as u8, 0);
            }
            TokenType::Greater => self.emit_byte(OpCode::Greater as u8, 0),
            TokenType::GreaterEqual => {
                self.emit_byte(OpCode::Less as u8, 0);
                self.emit_byte(OpCode::Not as u8, 0);
            }
            TokenType::Less => self.emit_byte(OpCode::Less as u8, 0),
            TokenType::LessEqual => {
                self.emit_byte(OpCode::Greater as u8, 0);
                self.emit_byte(OpCode::Not as u8, 0);
            }
            _ => {}
        }
    }
    
    fn emit_loop(&mut self, loop_start: usize) {
        self.emit_byte(OpCode::Loop as u8, 0);
        let offset = self.chunk.code.len() - loop_start + 2;
        if offset > u16::MAX as usize {
            // Error
        }
        self.emit_short(offset as u16, 0);
    }
}
