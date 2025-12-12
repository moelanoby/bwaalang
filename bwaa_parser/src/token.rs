use logos::Logos;

#[derive(Logos, Debug, Clone, Copy, PartialEq)]
pub enum TokenType {
    // Header
    #[token("[")] LeftBracket,
    #[token("]")] RightBracket,
    #[token("START")] Start,
    #[token("max_alloc")] MaxAlloc,
    #[token("imports")] Imports,
    #[token(":")] Colon,
    
    // Single-character tokens
    #[token("(")] LeftParen,
    #[token(")")] RightParen,
    #[token("{")] LeftBrace,
    #[token("}")] RightBrace,
    #[token(",")] Comma,
    #[token(".")] Dot,
    #[token("-")] Minus,
    #[token("+")] Plus,
    #[token(";")] Semicolon,
    #[token("/")] Slash,
    #[token("*")] Star,
    
    // One or two character tokens
    #[token("!")] Bang,
    #[token("!=")] BangEqual,
    #[token("=")] Equal,
    #[token("==")] EqualEqual,
    #[token(">")] Greater,
    #[token(">=")] GreaterEqual,
    #[token("<")] Less,
    #[token("<=")] LessEqual,
    
    // Literals
    #[regex("[a-zA-Z_][a-zA-Z0-9_]*")] Identifier,
    #[regex(r#""([^"\\]|\\.)*""#)] String,
    #[regex(r"[0-9]+(\.[0-9]+)?")] Number,
    
    // Keywords
    #[token("func")] Func,
    #[token("return")] Return,
    #[token("while")] While,
    #[token("print")] Print,
    #[token("true")] True,
    #[token("false")] False,
    #[token("null")] Null,
    #[token("var")] Var,
    #[token("if")] If,
    #[token("else")] Else,
    #[token("otherwise")] Otherwise,
    #[token("for")] For,
    #[token("and")] And,
    #[token("or")] Or,
    #[token("%")] Percent,
    
    // Indentation
    Indent,
    Dedent,
    #[token("\n")] Newline,
    
    #[regex(r"[ \t\f]+")]
    Whitespace,

    EOF,

    // Comments
    #[regex(r"//[^\n]*", logos::skip)]
    Comment,
}

#[derive(Debug, Clone)]
pub struct Token<'a> {
    pub token_type: TokenType,
    pub lexeme: &'a str,
    pub line: usize,
}

impl<'a> Token<'a> {
    pub fn new(token_type: TokenType, lexeme: &'a str, line: usize) -> Self {
        Self { token_type, lexeme, line }
    }
}
