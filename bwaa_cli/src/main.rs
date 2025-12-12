use std::env;
use std::fs;
use std::process;

use bwaa_parser::lexer::Lexer;
use bwaa_parser::parser::Parser;
use bwaa_compiler::compiler::Compiler;
use bwaa_vm::vm::{VM, InterpretResult};
use bwaa_vm::gc::Heap;
use bwaa_vm::jit::JIT;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: bwaa <script> [--jit]");
        process::exit(1);
    }

    let filename = &args[1];
    let use_jit = args.iter().any(|a| a == "--jit");
    
    let source = fs::read_to_string(filename).unwrap_or_else(|err| {
        eprintln!("Could not read file {}: {}", filename, err);
        process::exit(1);
    });

    // 1. Lexing
    let mut lexer = Lexer::new(&source);
    let tokens = lexer.scan_tokens();
    
    // 2. Parsing
    let mut parser = Parser::new(tokens.clone());
    let program = match parser.parse() {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("Parse Error: {}", msg);
            process::exit(1);
        }
    };
    
    // Parse max_alloc from header
    let max_alloc_str = &program.header.max_alloc;
    let max_alloc_mb: usize = if max_alloc_str.ends_with("MB") {
        max_alloc_str[..max_alloc_str.len()-2].parse().unwrap_or(40)
    } else {
        40
    };
    let max_alloc_bytes = max_alloc_mb * 1024 * 1024;

    // Create Heap
    let mut heap = Heap::new(max_alloc_bytes);

    // 3. Compiling
    let compiler = Compiler::new(&mut heap);
    let chunk = match compiler.compile(program) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("Compile Error: {}", msg);
            process::exit(1);
        }
    };

    // 4. Execution
    if use_jit {
        // JIT: Compile to native code and execute immediately
        let mut jit = JIT::new();
        match jit.compile_and_run(&chunk) {
            Ok(result) => println!("{}", result),
            Err(msg) => {
                eprintln!("JIT Error: {}", msg);
                process::exit(1);
            }
        }
    } else {
        // Interpreter mode
        let mut vm = VM::new(heap);
        match vm.interpret(chunk) {
            InterpretResult::Ok => {},
            InterpretResult::CompileError => {
                eprintln!("Runtime Compile Error");
                process::exit(1);
            },
            InterpretResult::RuntimeError(msg) => {
                eprintln!("Runtime Error: {}", msg);
                process::exit(1);
            },
        }
    }
}
