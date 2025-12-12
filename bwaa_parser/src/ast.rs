use crate::token::Token;
use num_bigint::BigInt;

#[derive(Debug, Clone)]
pub struct Program<'a> {
    pub header: Header,
    pub statements: Vec<Statement<'a>>,
}

#[derive(Debug, Clone)]
pub struct Header {
    pub max_alloc: String,
    pub imports: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Statement<'a> {
    Expression(Expression<'a>),
    Function {
        name: Token<'a>,
        params: Vec<Token<'a>>,
        body: Vec<Statement<'a>>,
    },
    Conditional {
        condition: Expression<'a>,
        then_branch: Vec<Statement<'a>>,
        otherwise_branch: Option<Vec<Statement<'a>>>, // NEW: otherwise: block
    },
    While {
        condition: Expression<'a>,
        body: Vec<Statement<'a>>,
    },
    For {  // NEW: for loop
        init: Option<Box<Statement<'a>>>,
        condition: Option<Expression<'a>>,
        increment: Option<Expression<'a>>,
        body: Vec<Statement<'a>>,
    },
    Return {
        keyword: Token<'a>,
        value: Option<Expression<'a>>,
    },
    Print {
        expression: Expression<'a>,
    },
    Var {
        name: Token<'a>,
        initializer: Option<Expression<'a>>,
    },
    Block(Vec<Statement<'a>>),
}

#[derive(Debug, Clone)]
pub enum Expression<'a> {
    Binary {
        left: Box<Expression<'a>>,
        operator: Token<'a>,
        right: Box<Expression<'a>>,
    },
    Unary {
        operator: Token<'a>,
        right: Box<Expression<'a>>,
    },
    Literal(LiteralValue),
    Variable(Token<'a>),
    Assign {
        name: Token<'a>,
        value: Box<Expression<'a>>,
    },
    Call {
        callee: Box<Expression<'a>>,
        paren: Token<'a>,
        arguments: Vec<Expression<'a>>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LiteralValue {
    Integer(BigInt),
    Float(f64),
    String(String),
    Boolean(bool),
    Null,
}
