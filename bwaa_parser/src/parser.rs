use crate::token::{Token, TokenType};
use crate::ast::{Program, Header, Statement, Expression, LiteralValue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Precedence {
    None,
    Assignment,  // =
    Or,          // or
    And,         // and
    Equality,    // == !=
    Comparison,  // < > <= >=
    Term,        // + -
    Factor,      // * /
    Unary,       // ! -
    Call,        // . ()
    Primary,
}

pub struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    current: usize,
}

impl<'a> Parser<'a> {
    pub fn new(tokens: Vec<Token<'a>>) -> Self {
        Self {
            tokens,
            current: 0,
        }
    }

    pub fn parse(&mut self) -> Result<Program<'a>, String> {
        let header = self.parse_header()?;
        let mut statements = Vec::new();
        while !self.is_at_end() {
            if let Some(stmt) = self.declaration()? {
                statements.push(stmt);
            }
        }
        Ok(Program { header, statements })
    }

    fn parse_header(&mut self) -> Result<Header, String> {
        self.consume(TokenType::LeftBracket, "Expect '[' at start of file.")?;
        self.consume(TokenType::Start, "Expect 'START' after '['.")?;
        
        let mut max_alloc = "40MB".to_string();
        let mut imports = Vec::new();

        while !self.check(TokenType::RightBracket) && !self.is_at_end() {
            if self.match_token(TokenType::MaxAlloc) {
                self.consume(TokenType::Colon, "Expect ':' after max_alloc.")?;
                let num_lexeme = self.consume(TokenType::Number, "Expect size for max_alloc.")?.lexeme;
                let unit_lexeme = self.consume(TokenType::Identifier, "Expect unit (MB/KB) for max_alloc.")?.lexeme;
                max_alloc = format!("{}{}", num_lexeme, unit_lexeme);
            } else if self.match_token(TokenType::Imports) {
                self.consume(TokenType::Colon, "Expect ':' after imports.")?;
                loop {
                    let pkg = self.consume(TokenType::Identifier, "Expect package name.")?;
                    imports.push(pkg.lexeme.to_string());
                    if !self.match_token(TokenType::Comma) {
                        break;
                    }
                }
            } else {
                self.advance();
            }
        }

        self.consume(TokenType::RightBracket, "Expect ']' after header.")?;
        Ok(Header { max_alloc, imports })
    }

    fn declaration(&mut self) -> Result<Option<Statement<'a>>, String> {
        while self.match_tokens(&[TokenType::Newline, TokenType::Indent]) {}
        
        if self.is_at_end() || self.check(TokenType::RightBrace) || self.check(TokenType::Dedent) {
            return Ok(None);
        }

        if self.match_token(TokenType::Func) {
            return Ok(Some(self.function("function")?));
        }
        if self.match_token(TokenType::Var) {
            return Ok(Some(self.var_declaration()?));
        }
        if self.match_token(TokenType::While) {
            return Ok(Some(self.while_statement()?));
        }
        if self.match_token(TokenType::For) {
            return Ok(Some(self.for_statement()?));
        }
        if self.match_token(TokenType::Return) {
            return Ok(Some(self.return_statement()?));
        }
        if self.match_token(TokenType::Print) {
            return Ok(Some(self.print_statement()?));
        }

        let expr = self.expression()?;
        
        if self.match_token(TokenType::Colon) {
            return Ok(Some(self.conditional_statement(expr)?));
        }
        
        Ok(Some(Statement::Expression(expr)))
    }

    fn function(&mut self, kind: &str) -> Result<Statement<'a>, String> {
        let name = self.consume(TokenType::Identifier, &format!("Expect {} name.", kind))?.clone();
        self.consume(TokenType::LeftParen, &format!("Expect '(' after {} name.", kind))?;
        let mut params = Vec::new();
        if !self.check(TokenType::RightParen) {
            loop {
                params.push(self.consume(TokenType::Identifier, "Expect parameter name.")?.clone());
                if !self.match_token(TokenType::Comma) { break; }
            }
        }
        self.consume(TokenType::RightParen, "Expect ')' after parameters.")?;
        self.consume(TokenType::LeftBrace, &format!("Expect '{{' before {} body.", kind))?;
        let body = self.block_braces()?;
        Ok(Statement::Function { name, params, body })
    }

    fn var_declaration(&mut self) -> Result<Statement<'a>, String> {
        let name = self.consume(TokenType::Identifier, "Expect variable name.")?.clone();

        let mut initializer = None;
        if self.match_token(TokenType::Equal) {
            initializer = Some(self.expression()?);
        }

        self.consume(TokenType::Semicolon, "Expect ';' after variable declaration.")?;
        Ok(Statement::Var { name, initializer })
    }

    fn while_statement(&mut self) -> Result<Statement<'a>, String> {
        let condition = self.expression()?;
        self.consume(TokenType::LeftBrace, "Expect '{' after while condition.")?;
        let body = self.block_braces()?;
        Ok(Statement::While { condition, body })
    }

    fn for_statement(&mut self) -> Result<Statement<'a>, String> {
        self.consume(TokenType::LeftParen, "Expect '(' after 'for'.")?;
        
        // Initializer
        let init = if self.match_token(TokenType::Semicolon) {
            None
        } else if self.match_token(TokenType::Var) {
            Some(Box::new(self.var_declaration()?))
        } else {
            let expr = self.expression()?;
            self.consume(TokenType::Semicolon, "Expect ';' after for initializer.")?;
            Some(Box::new(Statement::Expression(expr)))
        };
        
        // Condition
        let condition = if !self.check(TokenType::Semicolon) {
            Some(self.expression()?)
        } else {
            None
        };
        self.consume(TokenType::Semicolon, "Expect ';' after for condition.")?;
        
        // Increment
        let increment = if !self.check(TokenType::RightParen) {
            Some(self.expression()?)
        } else {
            None
        };
        self.consume(TokenType::RightParen, "Expect ')' after for clauses.")?;
        
        // Body
        self.consume(TokenType::LeftBrace, "Expect '{' before for body.")?;
        let body = self.block_braces()?;
        
        Ok(Statement::For { init, condition, increment, body })
    }

    fn conditional_statement(&mut self, condition: Expression<'a>) -> Result<Statement<'a>, String> {
        self.consume(TokenType::Newline, "Expect newline after conditional header.")?;
        self.consume(TokenType::Indent, "Expect indentation for conditional block.")?;
        
        let mut then_branch = Vec::new();
        while !self.check(TokenType::Dedent) && !self.is_at_end() {
            if let Some(stmt) = self.declaration()? {
                then_branch.push(stmt);
            }
        }
        self.consume(TokenType::Dedent, "Expect dedent after conditional block.")?;
        
        // Check for otherwise: block
        let otherwise_branch = if self.match_token(TokenType::Otherwise) {
            self.consume(TokenType::Colon, "Expect ':' after 'otherwise'.")?;
            self.consume(TokenType::Newline, "Expect newline after 'otherwise:'.")?;
            self.consume(TokenType::Indent, "Expect indentation for otherwise block.")?;
            
            let mut otherwise_stmts = Vec::new();
            while !self.check(TokenType::Dedent) && !self.is_at_end() {
                if let Some(stmt) = self.declaration()? {
                    otherwise_stmts.push(stmt);
                }
            }
            self.consume(TokenType::Dedent, "Expect dedent after otherwise block.")?;
            Some(otherwise_stmts)
        } else {
            None
        };
        
        Ok(Statement::Conditional { condition, then_branch, otherwise_branch })
    }

    fn block_braces(&mut self) -> Result<Vec<Statement<'a>>, String> {
        let mut statements = Vec::new();
        while !self.check(TokenType::RightBrace) && !self.is_at_end() {
            while self.match_token(TokenType::Dedent) {}
            if self.check(TokenType::RightBrace) { break; }
            
            if let Some(stmt) = self.declaration()? {
                statements.push(stmt);
            }
        }
        if !self.check(TokenType::RightBrace) {
             return Err(format!("Expect '}}' after block. Got {:?}", self.peek()));
        }
        self.consume(TokenType::RightBrace, "Expect '}' after block.")?;
        Ok(statements)
    }

    fn return_statement(&mut self) -> Result<Statement<'a>, String> {
        let keyword = self.previous().clone();
        let value = if !self.check(TokenType::Newline) && !self.check(TokenType::RightBrace) {
            Some(self.expression()?)
        } else {
            None
        };
        Ok(Statement::Return { keyword, value })
    }

    fn print_statement(&mut self) -> Result<Statement<'a>, String> {
        let value = self.expression()?;
        Ok(Statement::Print { expression: value })
    }

    fn expression(&mut self) -> Result<Expression<'a>, String> {
        self.parse_precedence(Precedence::Assignment)
    }

    // Pratt parser - more efficient than recursive descent
    fn parse_precedence(&mut self, precedence: Precedence) -> Result<Expression<'a>, String> {
        let mut expr = self.parse_prefix()?;

        while precedence <= self.get_precedence() {
            expr = self.parse_infix(expr)?;
        }

        Ok(expr)
    }

    fn parse_prefix(&mut self) -> Result<Expression<'a>, String> {
        if self.match_token(TokenType::False) {
            return Ok(Expression::Literal(LiteralValue::Boolean(false)));
        }
        if self.match_token(TokenType::True) {
            return Ok(Expression::Literal(LiteralValue::Boolean(true)));
        }
        if self.match_token(TokenType::Null) {
            return Ok(Expression::Literal(LiteralValue::Null));
        }

        if self.match_token(TokenType::Number) {
            let lexeme = self.previous().lexeme;
            if lexeme.contains('.') {
                let val = lexeme.parse::<f64>().unwrap_or(0.0);
                return Ok(Expression::Literal(LiteralValue::Float(val)));
            } else {
                let val = lexeme.parse::<num_bigint::BigInt>()
                    .unwrap_or_else(|_| num_bigint::BigInt::from(0));
                return Ok(Expression::Literal(LiteralValue::Integer(val)));
            }
        }

        if self.match_token(TokenType::String) {
            let s = self.previous().lexeme;
            let content = s[1..s.len()-1].to_string();
            return Ok(Expression::Literal(LiteralValue::String(content)));
        }

        if self.match_token(TokenType::Identifier) {
            return Ok(Expression::Variable(self.previous().clone()));
        }

        if self.match_token(TokenType::LeftParen) {
            let expr = self.expression()?;
            self.consume(TokenType::RightParen, "Expect ')' after expression.")?;
            return Ok(expr);
        }

        if self.match_tokens(&[TokenType::Bang, TokenType::Minus]) {
            let operator = self.previous().clone();
            let right = self.parse_precedence(Precedence::Unary)?;
            return Ok(Expression::Unary { operator, right: Box::new(right) });
        }

        Err(format!("Expect expression. Got {:?}", self.peek()))
    }

    fn parse_infix(&mut self, left: Expression<'a>) -> Result<Expression<'a>, String> {
        if self.match_token(TokenType::Equal) {
            let right = self.parse_precedence(Precedence::Assignment)?;
            if let Expression::Variable(name) = left {
                return Ok(Expression::Assign { name, value: Box::new(right) });
            }
            return Err("Invalid assignment target.".to_string());
        }

        if self.match_tokens(&[
            TokenType::Plus, TokenType::Minus, TokenType::Star, TokenType::Slash,
            TokenType::Percent, TokenType::And, TokenType::Or,
            TokenType::EqualEqual, TokenType::BangEqual,
            TokenType::Greater, TokenType::GreaterEqual,
            TokenType::Less, TokenType::LessEqual,
        ]) {
            let operator = self.previous().clone();
            let precedence = self.get_token_precedence(&operator.token_type);
            let right = self.parse_precedence(precedence)?;
            return Ok(Expression::Binary {
                left: Box::new(left),
                operator,
                right: Box::new(right),
            });
        }

        if self.match_token(TokenType::LeftParen) {
            let mut arguments = Vec::new();
            if !self.check(TokenType::RightParen) {
                loop {
                    arguments.push(self.expression()?);
                    if !self.match_token(TokenType::Comma) { break; }
                }
            }
            let paren = self.consume(TokenType::RightParen, "Expect ')' after arguments.")?.clone();
            return Ok(Expression::Call {
                callee: Box::new(left),
                paren,
                arguments,
            });
        }

        Err(format!("Unexpected infix operator: {:?}", self.peek()))
    }

    fn get_precedence(&self) -> Precedence {
        if self.is_at_end() {
            return Precedence::None;
        }
        self.get_token_precedence(&self.peek().token_type)
    }

    #[inline]
    fn get_token_precedence(&self, token_type: &TokenType) -> Precedence {
        match token_type {
            TokenType::Equal => Precedence::Assignment,
            TokenType::Or => Precedence::Or,
            TokenType::And => Precedence::And,
            TokenType::EqualEqual | TokenType::BangEqual => Precedence::Equality,
            TokenType::Less | TokenType::LessEqual 
            | TokenType::Greater | TokenType::GreaterEqual => Precedence::Comparison,
            TokenType::Plus | TokenType::Minus => Precedence::Term,
            TokenType::Star | TokenType::Slash | TokenType::Percent => Precedence::Factor,
            TokenType::LeftParen => Precedence::Call,
            _ => Precedence::None,
        }
    }

    // Helpers
    fn match_token(&mut self, token_type: TokenType) -> bool {
        if self.check(token_type) {
            self.advance();
            return true;
        }
        false
    }

    fn match_tokens(&mut self, types: &[TokenType]) -> bool {
        for t in types {
            if self.check(*t) {
                self.advance();
                return true;
            }
        }
        false
    }

    #[inline]
    fn check(&self, token_type: TokenType) -> bool {
        if self.is_at_end() { return false; }
        self.peek().token_type == token_type
    }

    fn advance(&mut self) -> &Token<'a> {
        if !self.is_at_end() { self.current += 1; }
        self.previous()
    }

    #[inline]
    fn is_at_end(&self) -> bool {
        self.peek().token_type == TokenType::EOF
    }

    #[inline]
    fn peek(&self) -> &Token<'a> {
        &self.tokens[self.current]
    }

    #[inline]
    fn previous(&self) -> &Token<'a> {
        &self.tokens[self.current - 1]
    }

    fn consume(&mut self, token_type: TokenType, message: &str) -> Result<&Token<'a>, String> {
        if self.check(token_type) {
            Ok(self.advance())
        } else {
            Err(message.to_string())
        }
    }
}
