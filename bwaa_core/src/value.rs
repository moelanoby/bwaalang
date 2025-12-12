use std::rc::Rc;
use num_bigint::BigInt;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Boolean(bool),
    SmallInt(i32),   // Inline small integers (-2^31 to 2^31-1)
    Integer(usize),  // Handle to Heap::BigInt (for large integers)
    Float(f64),
    String(usize),   // Handle to Heap::String
    Function(usize), // Handle to Heap::Function
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub chunk: Rc<crate::bytecode::Chunk>,
    pub arity: usize,
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Boolean(b) => write!(f, "{}", b),
            Value::SmallInt(i) => write!(f, "{}", i),
            Value::Integer(h) => write!(f, "<int {}>", h),
            Value::Float(fl) => write!(f, "{}", fl),
            Value::String(h) => write!(f, "<str {}>", h),
            Value::Function(h) => write!(f, "<fn {}>", h),
        }
    }
}
