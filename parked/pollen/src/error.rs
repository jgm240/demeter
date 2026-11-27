use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Syntax,
    Runtime,
    /// `exit(code)` was called.
    Exit(i32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub line: u32,
    pub msg: String,
    pub kind: Kind,
}

impl Error {
    pub fn syntax(line: u32, msg: impl Into<String>) -> Self {
        Error { line, msg: msg.into(), kind: Kind::Syntax }
    }
    pub fn runtime(line: u32, msg: impl Into<String>) -> Self {
        Error { line, msg: msg.into(), kind: Kind::Runtime }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {}: {}", self.line, self.msg)
        } else {
            write!(f, "{}", self.msg)
        }
    }
}

impl std::error::Error for Error {}
