use crate::token::{Token, TokenType};
use logos::Logos;

pub struct Lexer<'a> {
    source: &'a str,
    tokens: Vec<Token<'a>>,
    indent_stack: Vec<usize>,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            tokens: Vec::new(),
            indent_stack: vec![0],
        }
    }

    pub fn scan_tokens(&mut self) -> &Vec<Token<'a>> {
        let mut lexer = TokenType::lexer(self.source);
        let mut line = 1;
        let mut start_of_line = true;

        while let Some(result) = lexer.next() {
            match result {
                Ok(token_type) => {
                    let text = lexer.slice();

                    if token_type == TokenType::Newline {
                        line += 1;
                        self.tokens.push(Token::new(TokenType::Newline, text, line));
                        start_of_line = true;
                        continue;
                    }

                    if token_type == TokenType::Whitespace {
                        if start_of_line {
                            let spaces = text.len();
                            let current_indent = *self.indent_stack.last().unwrap();
                            
                            if spaces > current_indent {
                                self.indent_stack.push(spaces);
                                self.tokens.push(Token::new(TokenType::Indent, "", line));
                            } else if spaces < current_indent {
                                while spaces < *self.indent_stack.last().unwrap() {
                                    self.indent_stack.pop();
                                    self.tokens.push(Token::new(TokenType::Dedent, "", line));
                                }
                            }
                            start_of_line = false;
                        }
                        continue;
                    }

                    if start_of_line {
                        let spaces = 0;
                        let current_indent = *self.indent_stack.last().unwrap();
                        if spaces < current_indent {
                             while spaces < *self.indent_stack.last().unwrap() {
                                self.indent_stack.pop();
                                self.tokens.push(Token::new(TokenType::Dedent, "", line));
                            }
                        }
                        start_of_line = false;
                    }

                    self.tokens.push(Token::new(token_type, text, line));
                }
                Err(_) => {
                    // Skip invalid characters or handle error
                    // For now we just ignore it to keep it simple and "fast" (lol)
                    // In a real compiler we'd emit an error.
                }
            }
        }
        
        while *self.indent_stack.last().unwrap() > 0 {
            self.indent_stack.pop();
            self.tokens.push(Token::new(TokenType::Dedent, "", line));
        }

        self.tokens.push(Token::new(TokenType::EOF, "", line));
        &self.tokens
    }
}
