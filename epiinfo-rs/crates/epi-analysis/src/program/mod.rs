//! Epi Info's Analysis command language: lexer, parser and (next) interpreter.

pub mod lexer;
pub mod parser;

pub use parser::{parse, BinOp, Expr, ParseError, RecodeFrom, Stmt};
