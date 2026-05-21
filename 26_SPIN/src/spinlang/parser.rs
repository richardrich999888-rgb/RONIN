//! SpinLang Parser
//!
//! Parses a token stream into a SpinLang AST.

use super::lexer::{Lexer, Token, TokenKind};
use super::ast::*;

/// Parser error
#[derive(Debug)]
pub struct ParseError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Parse error at {}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for ParseError {}

type ParseResult<T> = Result<T, ParseError>;

/// The SpinLang parser
pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(source: &str) -> Self {
        Self {
            tokens: Lexer::new(source).tokenize(),
            pos: 0,
        }
    }
    
    fn current(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }
    
    fn advance(&mut self) -> &Token {
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        self.current()
    }
    
    fn expect(&mut self, kind: TokenKind) -> ParseResult<&Token> {
        let current = self.current().clone();
        if std::mem::discriminant(&current.kind) == std::mem::discriminant(&kind) {
            self.advance();
            Ok(&self.tokens[self.pos - 1])
        } else {
            Err(ParseError {
                message: format!("Expected {:?}, found {:?}", kind, current.kind),
                line: current.line,
                column: current.column,
            })
        }
    }
    
    fn expect_identifier(&mut self) -> ParseResult<String> {
        let current = self.current().clone();
        match &current.kind {
            TokenKind::Identifier(s) => {
                let name = s.clone();
                self.advance();
                Ok(name)
            }
            _ => Err(ParseError {
                message: format!("Expected identifier, found {:?}", current.kind),
                line: current.line,
                column: current.column,
            })
        }
    }
    
    fn expect_integer(&mut self) -> ParseResult<u64> {
        let current = self.current().clone();
        match current.kind {
            TokenKind::Integer(n) => {
                self.advance();
                Ok(n)
            }
            _ => Err(ParseError {
                message: format!("Expected integer, found {:?}", current.kind),
                line: current.line,
                column: current.column,
            })
        }
    }
    
    fn expect_float(&mut self) -> ParseResult<f64> {
        let current = self.current().clone();
        match &current.kind {
            TokenKind::Float(s) => {
                let val = s.parse::<f64>().unwrap_or(0.0);
                self.advance();
                Ok(val)
            }
            TokenKind::Integer(n) => {
                self.advance();
                Ok(*n as f64)
            }
            _ => Err(ParseError {
                message: format!("Expected float, found {:?}", current.kind),
                line: current.line,
                column: current.column,
            })
        }
    }
    
    /// Parse a complete program
    pub fn parse(&mut self) -> ParseResult<Program> {
        let mut program = Program::new();
        
        while !matches!(self.current().kind, TokenKind::Eof) {
            let lattice = self.parse_lattice()?;
            program.add_lattice(lattice);
        }
        
        Ok(program)
    }
    
    /// Parse a lattice definition
    fn parse_lattice(&mut self) -> ParseResult<LatticeDefinition> {
        self.expect(TokenKind::Lattice)?;
        let name = self.expect_identifier()?;
        self.expect(TokenKind::LeftBrace)?;
        
        let mut lattice = LatticeDefinition::new(name);
        
        // Parse lattice contents
        loop {
            match &self.current().kind {
                TokenKind::RightBrace => {
                    self.advance();
                    break;
                }
                TokenKind::Config => {
                    lattice.config = self.parse_config()?;
                }
                TokenKind::Cell => {
                    let cell = self.parse_cell()?;
                    lattice.cells.push(cell);
                }
                TokenKind::Wire => {
                    let wire = self.parse_wire()?;
                    lattice.wires.push(wire);
                }
                TokenKind::Constraint => {
                    let constraint = self.parse_constraint_block()?;
                    lattice.constraints.push(constraint);
                }
                TokenKind::Identifier(s) if s == "instance" => {
                    let instance = self.parse_instance()?;
                    lattice.instances.push(instance);
                }
                TokenKind::Eof => {
                    return Err(ParseError {
                        message: "Unexpected end of file in lattice".to_string(),
                        line: self.current().line,
                        column: self.current().column,
                    });
                }
                _ => {
                    return Err(ParseError {
                        message: format!("Unexpected token in lattice: {:?}", self.current().kind),
                        line: self.current().line,
                        column: self.current().column,
                    });
                }
            }
        }
        
        Ok(lattice)
    }
    
    /// Parse config block
    fn parse_config(&mut self) -> ParseResult<Config> {
        self.expect(TokenKind::Config)?;
        self.expect(TokenKind::LeftBrace)?;
        
        let mut config = Config::default();
        
        loop {
            match &self.current().kind {
                TokenKind::RightBrace => {
                    self.advance();
                    break;
                }
                TokenKind::Resolution => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    config.resolution = self.parse_resolution()?;
                    self.expect(TokenKind::Semicolon)?;
                }
                TokenKind::Alignment => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    config.alignment = self.expect_float()?;
                    self.expect(TokenKind::Semicolon)?;
                }
                TokenKind::EvolutionRate => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    config.evolution_rate = self.expect_float()?;
                    self.expect(TokenKind::Semicolon)?;
                }
                TokenKind::Coupling => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    config.coupling = self.expect_float()?;
                    self.expect(TokenKind::Semicolon)?;
                }
                TokenKind::MaxTicks => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    config.max_ticks = self.expect_integer()?;
                    self.expect(TokenKind::Semicolon)?;
                }
                _ => {
                    return Err(ParseError {
                        message: format!("Unexpected token in config: {:?}", self.current().kind),
                        line: self.current().line,
                        column: self.current().column,
                    });
                }
            }
        }
        
        Ok(config)
    }
    
    fn parse_resolution(&mut self) -> ParseResult<Resolution> {
        let current = self.current().clone();
        let resolution = match &current.kind {
            TokenKind::Spin2 => Resolution::Spin2,
            TokenKind::Spin4 => Resolution::Spin4,
            TokenKind::Spin8 => Resolution::Spin8,
            TokenKind::Spin16 => Resolution::Spin16,
            TokenKind::Spin256 => Resolution::Spin256,
            _ => {
                return Err(ParseError {
                    message: format!("Expected resolution (SPIN2/4/8/16/256), found {:?}", current.kind),
                    line: current.line,
                    column: current.column,
                });
            }
        };
        self.advance();
        Ok(resolution)
    }
    
    /// Parse cell declaration
    fn parse_cell(&mut self) -> ParseResult<CellDecl> {
        self.expect(TokenKind::Cell)?;
        let name = self.expect_identifier()?;
        self.expect(TokenKind::Colon)?;
        
        let cell_type = match &self.current().kind {
            TokenKind::Input => { self.advance(); CellType::Input }
            TokenKind::Output => { self.advance(); CellType::Output }
            TokenKind::Internal => { self.advance(); CellType::Internal }
            _ => {
                return Err(ParseError {
                    message: format!("Expected cell type (input/output/internal), found {:?}", self.current().kind),
                    line: self.current().line,
                    column: self.current().column,
                });
            }
        };
        
        // Optional initialization
        let init = if matches!(self.current().kind, TokenKind::Equal) {
            self.advance();
            Some(self.parse_cell_init()?)
        } else {
            None
        };
        
        self.expect(TokenKind::Semicolon)?;
        
        Ok(CellDecl { name, cell_type, init })
    }
    
    fn parse_cell_init(&mut self) -> ParseResult<CellInit> {
        self.expect(TokenKind::LeftBrace)?;
        
        let mut phase: u16 = 0;
        let mut amplitude: u16 = 16;
        
        loop {
            match &self.current().kind {
                TokenKind::RightBrace => {
                    self.advance();
                    break;
                }
                TokenKind::Phase => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    
                    // Check for phase constant or integer
                    match &self.current().kind {
                        TokenKind::Integer(n) => {
                            phase = *n as u16;
                            self.advance();
                        }
                        TokenKind::Identifier(s) => {
                            if let Some(val) = phase_constants::from_name(s) {
                                phase = val;
                                self.advance();
                            } else {
                                return Err(ParseError {
                                    message: format!("Unknown phase constant: {}", s),
                                    line: self.current().line,
                                    column: self.current().column,
                                });
                            }
                        }
                        _ => {
                            return Err(ParseError {
                                message: "Expected phase value".to_string(),
                                line: self.current().line,
                                column: self.current().column,
                            });
                        }
                    }
                    
                    // Optional comma
                    if matches!(self.current().kind, TokenKind::Comma) {
                        self.advance();
                    }
                }
                TokenKind::Amplitude => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    amplitude = self.expect_integer()? as u16;
                    
                    // Optional comma
                    if matches!(self.current().kind, TokenKind::Comma) {
                        self.advance();
                    }
                }
                _ => {
                    return Err(ParseError {
                        message: format!("Unexpected token in cell init: {:?}", self.current().kind),
                        line: self.current().line,
                        column: self.current().column,
                    });
                }
            }
        }
        
        Ok(CellInit { phase, amplitude })
    }
    
    /// Parse wire declaration
    fn parse_wire(&mut self) -> ParseResult<WireDecl> {
        self.expect(TokenKind::Wire)?;
        let from = self.expect_identifier()?;
        
        let wire_type = match &self.current().kind {
            TokenKind::BiArrow => { self.advance(); WireType::Bidirectional }
            TokenKind::Arrow => { self.advance(); WireType::Forward }
            TokenKind::BackArrow => { self.advance(); WireType::Backward }
            _ => {
                return Err(ParseError {
                    message: format!("Expected wire type (<->/->/<-), found {:?}", self.current().kind),
                    line: self.current().line,
                    column: self.current().column,
                });
            }
        };
        
        let to = self.expect_identifier()?;
        self.expect(TokenKind::Semicolon)?;
        
        Ok(WireDecl { from, to, wire_type })
    }
    
    /// Parse constraint block
    fn parse_constraint_block(&mut self) -> ParseResult<ConstraintBlock> {
        self.expect(TokenKind::Constraint)?;
        self.expect(TokenKind::LeftBrace)?;
        
        let mut constraints = Vec::new();
        
        loop {
            match &self.current().kind {
                TokenKind::RightBrace => {
                    self.advance();
                    break;
                }
                TokenKind::Align => {
                    constraints.push(self.parse_align_constraint()?);
                }
                TokenKind::Identifier(_) => {
                    constraints.push(self.parse_assign_constraint()?);
                }
                _ => {
                    return Err(ParseError {
                        message: format!("Unexpected token in constraint block: {:?}", self.current().kind),
                        line: self.current().line,
                        column: self.current().column,
                    });
                }
            }
        }
        
        Ok(ConstraintBlock { constraints })
    }
    
    fn parse_align_constraint(&mut self) -> ParseResult<ConstraintExpr> {
        self.expect(TokenKind::Align)?;
        self.expect(TokenKind::LeftParen)?;
        let cell1 = self.expect_identifier()?;
        self.expect(TokenKind::Comma)?;
        let cell2 = self.expect_identifier()?;
        self.expect(TokenKind::RightParen)?;
        self.expect(TokenKind::Semicolon)?;
        
        Ok(ConstraintExpr::Align { cell1, cell2 })
    }
    
    fn parse_assign_constraint(&mut self) -> ParseResult<ConstraintExpr> {
        let cell = self.expect_identifier()?;
        self.expect(TokenKind::Dot)?;
        
        let constraint = match &self.current().kind {
            TokenKind::Phase => {
                self.advance();
                self.expect(TokenKind::Equal)?;
                let value = self.expect_integer()? as u16;
                self.expect(TokenKind::Semicolon)?;
                ConstraintExpr::PhaseAssign { cell, value: PhaseExpr::Literal(value) }
            }
            TokenKind::Amplitude => {
                self.advance();
                self.expect(TokenKind::Equal)?;
                let value = self.expect_integer()? as u16;
                self.expect(TokenKind::Semicolon)?;
                ConstraintExpr::AmplitudeAssign { cell, value }
            }
            _ => {
                return Err(ParseError {
                    message: format!("Expected .phase or .amplitude, found {:?}", self.current().kind),
                    line: self.current().line,
                    column: self.current().column,
                });
            }
        };
        
        Ok(constraint)
    }
    
    /// Parse instance declaration
    fn parse_instance(&mut self) -> ParseResult<InstanceDecl> {
        self.expect_identifier()?; // consume "instance"
        let name = self.expect_identifier()?;
        self.expect(TokenKind::Colon)?;
        let lattice_type = self.expect_identifier()?;
        self.expect(TokenKind::Semicolon)?;
        
        Ok(InstanceDecl { name, lattice_type })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_parse_simple_lattice() {
        let source = r#"
            lattice HalfAdder {
                config {
                    resolution: SPIN16;
                }
                cell A: input;
                cell B: input;
                cell Sum: output;
                cell Carry: output;
                wire A <-> Sum;
                wire B <-> Sum;
            }
        "#;
        
        let mut parser = Parser::new(source);
        let program = parser.parse().unwrap();
        
        assert_eq!(program.lattices.len(), 1);
        let lattice = &program.lattices[0];
        assert_eq!(lattice.name, "HalfAdder");
        assert_eq!(lattice.cells.len(), 4);
        assert_eq!(lattice.wires.len(), 2);
        assert_eq!(lattice.config.resolution, Resolution::Spin16);
    }
    
    #[test]
    fn test_parse_cell_init() {
        let source = r#"
            lattice Test {
                cell gate: internal = { phase: 5, amplitude: 16 };
            }
        "#;
        
        let mut parser = Parser::new(source);
        let program = parser.parse().unwrap();
        
        let cell = &program.lattices[0].cells[0];
        assert_eq!(cell.name, "gate");
        assert!(cell.init.is_some());
        let init = cell.init.as_ref().unwrap();
        assert_eq!(init.phase, 5);
        assert_eq!(init.amplitude, 16);
    }
    
    #[test]
    fn test_parse_wire_types() {
        let source = r#"
            lattice Test {
                cell A: input;
                cell B: output;
                cell C: internal;
                wire A <-> B;
                wire B -> C;
                wire C <- A;
            }
        "#;
        
        let mut parser = Parser::new(source);
        let program = parser.parse().unwrap();
        
        let wires = &program.lattices[0].wires;
        assert_eq!(wires[0].wire_type, WireType::Bidirectional);
        assert_eq!(wires[1].wire_type, WireType::Forward);
        assert_eq!(wires[2].wire_type, WireType::Backward);
    }
    
    #[test]
    fn test_parse_constraints() {
        let source = r#"
            lattice Test {
                cell A: input;
                cell B: output;
                constraint {
                    align(A, B);
                    A.phase = 0;
                    B.amplitude = 16;
                }
            }
        "#;
        
        let mut parser = Parser::new(source);
        let program = parser.parse().unwrap();
        
        let constraints = &program.lattices[0].constraints;
        assert_eq!(constraints.len(), 1);
        assert_eq!(constraints[0].constraints.len(), 3);
    }
}
