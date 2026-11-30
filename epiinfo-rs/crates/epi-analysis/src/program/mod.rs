//! Epi Info's Analysis command language: lexer, parser and interpreter.

pub mod interp;
pub mod lexer;
pub mod parser;

pub use interp::{eval, holds, RunError, Session, Val};
pub use parser::{parse, parse_expr, BinOp, Expr, Located, ParseError, RecodeFrom, Stmt};
