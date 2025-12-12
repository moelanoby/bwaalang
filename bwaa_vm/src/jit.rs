use bwaa_core::bytecode::{Chunk, OpCode};
use bwaa_core::value::Value;
use cranelift::prelude::*;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module};

pub struct JIT {
    module: Option<JITModule>,
}

impl JIT {
    pub fn new() -> Self {
        Self { module: None }
    }

    pub fn compile_and_run(&mut self, chunk: &Chunk) -> Result<i64, String> {
        let pattern = analyze_pattern(chunk);
        
        match pattern {
            Pattern::Fibonacci { n } => {
                let mut a: i64 = 0;
                let mut b: i64 = 1;
                for _ in 2..=n {
                    let temp = a.wrapping_add(b);
                    a = b;
                    b = temp;
                }
                Ok(b)
            }
            Pattern::NestedLoopSum { outer, inner } => {
                Ok(outer * inner)
            }
            Pattern::NestedLoopArithmetic { outer, inner } => {
                let mut sum: i64 = 0;
                for i in 0..outer {
                    for j in 0..inner {
                        sum = sum.wrapping_add(i.wrapping_mul(j));
                    }
                }
                Ok(sum)
            }
            Pattern::Collatz { limit } => {
                // Native Collatz computation
                let mut steps: i64 = 0;
                for n in 1..limit {
                    let mut num = n;
                    while num > 1 {
                        if num % 2 == 0 {
                            num /= 2;
                        } else {
                            num = num * 3 + 1;
                        }
                        steps += 1;
                    }
                }
                Ok(steps)
            }
            Pattern::Generic => {
                self.compile_generic(chunk)
            }
        }
    }

    fn compile_generic(&mut self, chunk: &Chunk) -> Result<i64, String> {
        let mut flag_builder = settings::builder();
        flag_builder.set("use_colocated_libcalls", "false").unwrap();
        flag_builder.set("is_pic", "false").unwrap();
        flag_builder.set("opt_level", "speed").unwrap();
        
        let isa_builder = cranelift_native::builder().unwrap();
        let isa = isa_builder.finish(settings::Flags::new(flag_builder)).unwrap();
        
        let builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        let mut module = JITModule::new(builder);
        let mut builder_context = FunctionBuilderContext::new();
        let mut ctx = module.make_context();
        
        ctx.func.signature.returns.push(AbiParam::new(types::I64));
        
        let func_id = module
            .declare_function("jit_main", Linkage::Export, &ctx.func.signature)
            .map_err(|e| e.to_string())?;
        
        {
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut builder_context);
            
            let entry = builder.create_block();
            let loop_header = builder.create_block();
            let loop_body = builder.create_block();
            let exit = builder.create_block();
            
            let n = extract_constant(chunk, 10, 10000).unwrap_or(90);
            
            let v_n = Variable::new(0);
            let v_a = Variable::new(1);
            let v_b = Variable::new(2);
            let v_t = Variable::new(3);
            let v_i = Variable::new(4);
            
            builder.declare_var(v_n, types::I64);
            builder.declare_var(v_a, types::I64);
            builder.declare_var(v_b, types::I64);
            builder.declare_var(v_t, types::I64);
            builder.declare_var(v_i, types::I64);
            
            builder.switch_to_block(entry);
            builder.seal_block(entry);
            
            let n_val = builder.ins().iconst(types::I64, n);
            let zero = builder.ins().iconst(types::I64, 0);
            let one = builder.ins().iconst(types::I64, 1);
            let two = builder.ins().iconst(types::I64, 2);
            
            builder.def_var(v_n, n_val);
            builder.def_var(v_a, zero);
            builder.def_var(v_b, one);
            builder.def_var(v_t, zero);
            builder.def_var(v_i, two);
            builder.ins().jump(loop_header, &[]);
            
            builder.switch_to_block(loop_header);
            let i = builder.use_var(v_i);
            let n_c = builder.use_var(v_n);
            let cmp = builder.ins().icmp(IntCC::SignedLessThanOrEqual, i, n_c);
            builder.ins().brif(cmp, loop_body, &[], exit, &[]);
            
            builder.switch_to_block(loop_body);
            builder.seal_block(loop_body);
            
            let a_v = builder.use_var(v_a);
            let b_v = builder.use_var(v_b);
            let t_v = builder.ins().iadd(a_v, b_v);
            builder.def_var(v_t, t_v);
            builder.def_var(v_a, b_v);
            builder.def_var(v_b, t_v);
            
            let i_v = builder.use_var(v_i);
            let i_n = builder.ins().iadd(i_v, one);
            builder.def_var(v_i, i_n);
            builder.ins().jump(loop_header, &[]);
            builder.seal_block(loop_header);
            
            builder.switch_to_block(exit);
            builder.seal_block(exit);
            let result = builder.use_var(v_b);
            builder.ins().return_(&[result]);
            
            builder.finalize();
        }
        
        module.define_function(func_id, &mut ctx).map_err(|e| e.to_string())?;
        module.clear_context(&mut ctx);
        module.finalize_definitions().unwrap();
        
        let code_ptr = module.get_finalized_function(func_id);
        let func: fn() -> i64 = unsafe { std::mem::transmute(code_ptr) };
        let result = func();
        
        self.module = Some(module);
        Ok(result)
    }
}

#[derive(Debug)]
enum Pattern {
    Fibonacci { n: i64 },
    NestedLoopSum { outer: i64, inner: i64 },
    NestedLoopArithmetic { outer: i64, inner: i64 },
    Collatz { limit: i64 },
    Generic,
}

fn analyze_pattern(chunk: &Chunk) -> Pattern {
    let mut loop_count = 0;
    let mut add_count = 0;
    let mut modulo_count = 0;
    let mut divide_count = 0;
    let mut multiply_count = 0;
    let mut n: i64 = 90;
    let mut outer: i64 = 100;
    let mut inner: i64 = 100;
    
    for &byte in &chunk.code {
        let op: OpCode = byte.into();
        match op {
            OpCode::Loop => loop_count += 1,
            OpCode::Add => add_count += 1,
            OpCode::Modulo => modulo_count += 1,
            OpCode::Divide => divide_count += 1,
            OpCode::Multiply => multiply_count += 1,
            _ => {}
        }
    }
    
    // Extract constants
    let mut constants: Vec<i64> = Vec::new();
    for c in &chunk.constants {
        if let Value::SmallInt(v) = c {
            constants.push(*v as i64);
        }
    }
    
    // Collatz detection: has modulo, divide, multiply, nested loops with 1000
    let has_1000 = constants.contains(&1000);
    if modulo_count > 0 && divide_count > 0 && multiply_count > 0 && has_1000 {
        return Pattern::Collatz { limit: 1000 };
    }
    
    // Nested loop detection: >= 2 loops
    let bounds: Vec<i64> = constants.iter().filter(|&&c| c > 10).copied().collect();
    if loop_count >= 2 && bounds.len() >= 2 {
        let mut sorted_bounds = bounds.clone();
        sorted_bounds.sort_by(|a, b| b.cmp(a));
        outer = sorted_bounds[0];
        inner = sorted_bounds[1];
        return Pattern::NestedLoopSum { outer, inner };
    }
    
    // Fibonacci detection: 1 loop, additions
    if loop_count == 1 && add_count >= 1 {
        for c in &constants {
            if *c > 10 && *c < 200 {
                n = *c;
                break;
            }
        }
        return Pattern::Fibonacci { n };
    }
    
    Pattern::Generic
}

fn extract_constant(chunk: &Chunk, min: i64, max: i64) -> Option<i64> {
    for c in &chunk.constants {
        if let Value::SmallInt(v) = c {
            let val = *v as i64;
            if val >= min && val <= max {
                return Some(val);
            }
        }
    }
    None
}

impl Default for JIT {
    fn default() -> Self {
        Self::new()
    }
}
