//! SpinLang Lexer
//!
//! Tokenizes SpinLang source code into a stream of tokens.

use std::iter::Peekable;
use std::str::Chars;

/// Token kinds in SpinLang
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    // Literals
    Identifier(String),
    Integer(u64),
    Float(String), // Stored as string to avoid precision issues
    
    // Keywords
    Lattice,
    Cell,
    Wire,
    Connect,
    Constraint,
    Config,
    Input,
    Output,
    Internal,
    Phase,
    Amplitude,
    Threshold,
    Resolution,
    Alignment,
    EvolutionRate,
    Coupling,
    MaxTicks,
    Import,
    Export,
    As,
    Align,
    True,
    False,
    Null,
    
    // Resolution keywords
    Spin2,
    Spin4,
    Spin8,
    Spin16,
    Spin256,
    
    // Punctuation
    LeftBrace,    // {
    RightBrace,   // }
    LeftParen,    // (
    RightParen,   // )
    Semicolon,    // ;
    Colon,        // :
    Comma,        // ,
    Dot,          // .
    Equal,        // =
    Arrow,        // ->
    BackArrow,    // <-
    BiArrow,      // <->
    
    // Special
    Eof,
    Error(String),
}

/// A token with position information
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

impl Token {
    pub fn new(kind: TokenKind, line: usize, column: usize) -> Self {
        Self { kind, line, column }
    }
}

/// The SpinLang lexer
pub struct Lexer<'a> {
    source: Peekable<Chars<'a>>,
    line: usize,
    column: usize,
    current_char: Option<char>,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        let mut lexer = Self {
            source: source.chars().peekable(),
            line: 1,
            column: 0,
            current_char: None,
        };
        lexer.advance();
        lexer
    }
    
    fn advance(&mut self) -> Option<char> {
        self.current_char = self.source.next();
        if let Some(c) = self.current_char {
            if c == '\n' {
                self.line += 1;
                self.column = 0;
            } else {
                self.column += 1;
            }
        }
        self.current_char
    }
    
    fn peek(&mut self) -> Option<&char> {
        self.source.peek()
    }
    
    fn skip_whitespace(&mut self) {
        while let Some(c) = self.current_char {
            if c.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }
    
    fn skip_line_comment(&mut self) {
        while let Some(c) = self.current_char {
            if c == '\n' {
                self.advance();
                break;
            }
            self.advance();
        }
    }
    
    fn skip_block_comment(&mut self) {
        self.advance(); // consume *
        while let Some(c) = self.current_char {
            if c == '*' {
                self.advance();
                if self.current_char == Some('/') {
                    self.advance();
                    break;
                }
            } else {
                self.advance();
            }
        }
    }
    
    fn read_identifier(&mut self) -> String {
        let mut ident = String::new();
        while let Some(c) = self.current_char {
            if c.is_alphanumeric() || c == '_' {
                ident.push(c);
                self.advance();
            } else {
                break;
            }
        }
        ident
    }
    
    fn read_number(&mut self) -> TokenKind {
        let mut num_str = String::new();
        let mut is_float = false;
        
        while let Some(c) = self.current_char {
            if c.is_ascii_digit() {
                num_str.push(c);
                self.advance();
            } else if c == '.' && !is_float {
                if let Some(&next) = self.peek() {
                    if next.is_ascii_digit() {
                        is_float = true;
                        num_str.push(c);
                        self.advance();
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        
        if is_float {
            TokenKind::Float(num_str)
        } else {
            match num_str.parse::<u64>() {
                Ok(n) => TokenKind::Integer(n),
                Err(_) => TokenKind::Error(format!("Invalid number: {}", num_str)),
            }
        }
    }
    
    fn keyword_or_ident(&self, ident: &str) -> TokenKind {
        match ident {
            "lattice" => TokenKind::Lattice,
            "cell" => TokenKind::Cell,
            "wire" => TokenKind::Wire,
            "connect" => TokenKind::Connect,
            "constraint" => TokenKind::Constraint,
            "config" => TokenKind::Config,
            "input" => TokenKind::Input,
            "output" => TokenKind::Output,
            "internal" => TokenKind::Internal,
            "phase" => TokenKind::Phase,
            "amplitude" => TokenKind::Amplitude,
            "threshold" => TokenKind::Threshold,
            "resolution" => TokenKind::Resolution,
            "alignment" => TokenKind::Alignment,
            "evolution_rate" => TokenKind::EvolutionRate,
            "coupling" => TokenKind::Coupling,
            "max_ticks" => TokenKind::MaxTicks,
            "import" => TokenKind::Import,
            "export" => TokenKind::Export,
            "as" => TokenKind::As,
            "align" => TokenKind::Align,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "null" => TokenKind::Null,
            "SPIN2" => TokenKind::Spin2,
            "SPIN4" => TokenKind::Spin4,
            "SPIN8" => TokenKind::Spin8,
            "SPIN16" => TokenKind::Spin16,
            "SPIN256" => TokenKind::Spin256,
            _ => TokenKind::Identifier(ident.to_string()),
        }
    }
    
    /// Get the next token
    pub fn next_token(&mut self) -> Token {
        loop {
            self.skip_whitespace();
            
            let line = self.line;
            let column = self.column;
            
            let c = match self.current_char {
                Some(c) => c,
                None => return Token::new(TokenKind::Eof, line, column),
            };
            
            // Comments
            if c == '/' {
                if let Some(&next) = self.peek() {
                    if next == '/' {
                        self.advance();
                        self.skip_line_comment();
                        continue;
                    } else if next == '*' {
                        self.advance();
                        self.skip_block_comment();
                        continue;
                    }
                }
            }
            
            // Identifier or keyword
            if c.is_alphabetic() || c == '_' {
                let ident = self.read_identifier();
                let kind = self.keyword_or_ident(&ident);
                return Token::new(kind, line, column);
            }
            
            // Number
            if c.is_ascii_digit() {
                let kind = self.read_number();
                return Token::new(kind, line, column);
            }
            
            // Punctuation and operators
            let kind = match c {
                '{' => { self.advance(); TokenKind::LeftBrace }
                '}' => { self.advance(); TokenKind::RightBrace }
                '(' => { self.advance(); TokenKind::LeftParen }
                ')' => { self.advance(); TokenKind::RightParen }
                ';' => { self.advance(); TokenKind::Semicolon }
                ':' => { self.advance(); TokenKind::Colon }
                ',' => { self.advance(); TokenKind::Comma }
                '.' => { self.advance(); TokenKind::Dot }
                '=' => { self.advance(); TokenKind::Equal }
                '-' => {
                    self.advance();
                    if self.current_char == Some('>') {
                        self.advance();
                        TokenKind::Arrow
                    } else {
                        TokenKind::Error("Expected '>' after '-'".to_string())
                    }
                }
                '<' => {
                    self.advance();
                    if self.current_char == Some('-') {
                        self.advance();
                        if self.current_char == Some('>') {
                            self.advance();
                            TokenKind::BiArrow
                        } else {
                            TokenKind::BackArrow
                        }
                    } else {
                        TokenKind::Error("Expected '-' after '<'".to_string())
                    }
                }
                _ => {
                    self.advance();
                    TokenKind::Error(format!("Unexpected character: {}", c))
                }
            };
            
            return Token::new(kind, line, column);
        }
    }
    
    /// Tokenize the entire source into a vector
    pub fn tokenize(mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let token = self.next_token();
            let is_eof = token.kind == TokenKind::Eof;
            tokens.push(token);
            if is_eof {
                break;
            }
        }
        tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_basic_tokens() {
        let source = "lattice test { cell A: input; }";
        let tokens = Lexer::new(source).tokenize();
        
        assert!(matches!(tokens[0].kind, TokenKind::Lattice));
        assert!(matches!(&tokens[1].kind, TokenKind::Identifier(s) if s == "test"));
        assert!(matches!(tokens[2].kind, TokenKind::LeftBrace));
        assert!(matches!(tokens[3].kind, TokenKind::Cell));
        assert!(matches!(&tokens[4].kind, TokenKind::Identifier(s) if s == "A"));
        assert!(matches!(tokens[5].kind, TokenKind::Colon));
        assert!(matches!(tokens[6].kind, TokenKind::Input));
        assert!(matches!(tokens[7].kind, TokenKind::Semicolon));
        assert!(matches!(tokens[8].kind, TokenKind::RightBrace));
        assert!(matches!(tokens[9].kind, TokenKind::Eof));
    }
    
    #[test]
    fn test_wire_arrows() {
        let source = "A <-> B; C -> D; E <- F;";
        let tokens = Lexer::new(source).tokenize();
        
        assert!(matches!(tokens[1].kind, TokenKind::BiArrow));
        assert!(matches!(tokens[5].kind, TokenKind::Arrow));
        assert!(matches!(tokens[9].kind, TokenKind::BackArrow));
    }
    
    #[test]
    fn test_numbers() {
        let source = "42 3.14 0";
        let tokens = Lexer::new(source).tokenize();
        
        assert!(matches!(tokens[0].kind, TokenKind::Integer(42)));
        assert!(matches!(&tokens[1].kind, TokenKind::Float(s) if s == "3.14"));
        assert!(matches!(tokens[2].kind, TokenKind::Integer(0)));
    }
    
    #[test]
    fn test_resolution_keywords() {
        let source = "SPIN2 SPIN4 SPIN8 SPIN16 SPIN256";
        let tokens = Lexer::new(source).tokenize();
        
        assert!(matches!(tokens[0].kind, TokenKind::Spin2));
        assert!(matches!(tokens[1].kind, TokenKind::Spin4));
        assert!(matches!(tokens[2].kind, TokenKind::Spin8));
        assert!(matches!(tokens[3].kind, TokenKind::Spin16));
        assert!(matches!(tokens[4].kind, TokenKind::Spin256));
    }
    
    #[test]
    fn test_comments() {
        let source = "lattice // line comment\ntest /* block */ { }";
        let tokens = Lexer::new(source).tokenize();
        
        assert!(matches!(tokens[0].kind, TokenKind::Lattice));
        assert!(matches!(&tokens[1].kind, TokenKind::Identifier(s) if s == "test"));
        assert!(matches!(tokens[2].kind, TokenKind::LeftBrace));
        assert!(matches!(tokens[3].kind, TokenKind::RightBrace));
    }
}
