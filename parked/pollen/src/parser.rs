//! Lexer and parser for Pollen.
use crate::error::Error;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Let, Fn, If, Else, While, For, In, Return, Break, Continue, True, False, Nil, And, Or, Not,
    LParen, RParen, LBrace, RBrace, LBracket, RBracket,
    Comma, Dot, Colon, Semi,
    Plus, Minus, Star, Slash, Percent,
    Assign, Eq, Ne, Lt, Le, Gt, Ge,
    Newline,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

pub fn lex(src: &str) -> Result<Vec<Token>, Error> {
    let chars: Vec<char> = src.chars().collect();
    let (mut i, mut line) = (0usize, 1u32);
    let mut out: Vec<Token> = vec![];
    let push = |out: &mut Vec<Token>, tok: Tok, line: u32| out.push(Token { tok, line });
    if src.starts_with("#!") {
        while i < chars.len() && chars[i] != '\n' {
            i += 1; // shebang line
        }
    }
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' => i += 1,
            '\n' => {
                if !matches!(out.last(), Some(Token { tok: Tok::Newline, .. }) | None) {
                    push(&mut out, Tok::Newline, line);
                }
                line += 1;
                i += 1;
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '"' | '\'' => {
                let quote = c;
                let start_line = line;
                i += 1;
                let mut s = String::new();
                loop {
                    match chars.get(i) {
                        None | Some('\n') => return Err(Error::syntax(start_line, "unterminated string")),
                        Some(&q) if q == quote => {
                            i += 1;
                            break;
                        }
                        Some('\\') => {
                            i += 1;
                            match chars.get(i) {
                                Some('n') => s.push('\n'),
                                Some('t') => s.push('\t'),
                                Some('r') => s.push('\r'),
                                Some('0') => s.push('\0'),
                                Some('\\') => s.push('\\'),
                                Some('"') => s.push('"'),
                                Some('\'') => s.push('\''),
                                _ => return Err(Error::syntax(line, "unknown escape sequence")),
                            }
                            i += 1;
                        }
                        Some(&ch) => {
                            s.push(ch);
                            i += 1;
                        }
                    }
                }
                push(&mut out, Tok::Str(s), start_line);
            }
            '0'..='9' => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if chars.get(i) == Some(&'.') && chars.get(i + 1).map_or(false, |d| d.is_ascii_digit()) {
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let text: String = chars[start..i].iter().collect();
                push(&mut out, Tok::Num(text.parse().map_err(|_| Error::syntax(line, "bad number"))?), line);
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let tok = match word.as_str() {
                    "let" => Tok::Let, "fn" => Tok::Fn, "if" => Tok::If, "else" => Tok::Else, "while" => Tok::While,
                    "for" => Tok::For, "in" => Tok::In, "return" => Tok::Return, "break" => Tok::Break,
                    "continue" => Tok::Continue, "true" => Tok::True, "false" => Tok::False, "nil" => Tok::Nil,
                    "and" => Tok::And, "or" => Tok::Or, "not" => Tok::Not,
                    _ => Tok::Ident(word),
                };
                push(&mut out, tok, line);
            }
            _ => {
                let next = chars.get(i + 1).copied();
                let (tok, len) = match (c, next) {
                    ('=', Some('=')) => (Tok::Eq, 2),
                    ('!', Some('=')) => (Tok::Ne, 2),
                    ('<', Some('=')) => (Tok::Le, 2),
                    ('>', Some('=')) => (Tok::Ge, 2),
                    ('&', Some('&')) => (Tok::And, 2),
                    ('|', Some('|')) => (Tok::Or, 2),
                    ('(', _) => (Tok::LParen, 1), (')', _) => (Tok::RParen, 1),
                    ('{', _) => (Tok::LBrace, 1), ('}', _) => (Tok::RBrace, 1),
                    ('[', _) => (Tok::LBracket, 1), (']', _) => (Tok::RBracket, 1),
                    (',', _) => (Tok::Comma, 1), ('.', _) => (Tok::Dot, 1), (':', _) => (Tok::Colon, 1), (';', _) => (Tok::Semi, 1),
                    ('+', _) => (Tok::Plus, 1), ('-', _) => (Tok::Minus, 1), ('*', _) => (Tok::Star, 1),
                    ('/', _) => (Tok::Slash, 1), ('%', _) => (Tok::Percent, 1),
                    ('=', _) => (Tok::Assign, 1), ('<', _) => (Tok::Lt, 1), ('>', _) => (Tok::Gt, 1),
                    ('!', _) => (Tok::Not, 1),
                    _ => return Err(Error::syntax(line, format!("unexpected character '{}'", c))),
                };
                push(&mut out, tok, line);
                i += len;
            }
        }
    }
    push(&mut out, Tok::Newline, line);
    push(&mut out, Tok::Eof, line);
    Ok(out)
}

// ---- AST ----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Add, Sub, Mul, Div, Rem, Eq, Ne, Lt, Le, Gt, Ge, Neg, Not,
}

#[derive(Debug)]
pub struct FuncDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
}

#[derive(Debug)]
pub enum Expr {
    Num(f64),
    Str(String),
    Bool(bool),
    Nil,
    Ident(String, u32),
    List(Vec<Expr>),
    Map(Vec<(String, Expr)>),
    Unary(Op, Box<Expr>, u32),
    Binary(Op, Box<Expr>, Box<Expr>, u32),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>, u32),
    Index(Box<Expr>, Box<Expr>, u32),
    Member(Box<Expr>, String, u32),
    Func(Rc<FuncDef>),
}

#[derive(Debug)]
pub enum Stmt {
    Let(String, Expr, u32),
    Assign(Expr, Expr, u32),
    Expr(Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>),
    While(Expr, Vec<Stmt>, u32),
    For(String, Expr, Vec<Stmt>, u32),
    Return(Option<Expr>),
    Break(u32),
    Continue(u32),
    FnDecl(String, Rc<FuncDef>),
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

const MAX_NESTING: usize = 100;

pub fn parse(src: &str) -> Result<Vec<Stmt>, Error> {
    let mut p = Parser { toks: lex(src)?, pos: 0 };
    let mut out = vec![];
    p.skip_newlines();
    while p.peek() != &Tok::Eof {
        out.push(p.stmt(0)?);
        p.end_stmt()?;
        p.skip_newlines();
    }
    Ok(out)
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }
    fn line(&self) -> u32 {
        self.toks[self.pos].line
    }
    fn next(&mut self) -> Tok {
        let t = self.toks[self.pos].tok.clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        t
    }
    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Semi) {
            self.next();
        }
    }
    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == t {
            self.next();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: Tok, what: &str) -> Result<(), Error> {
        if self.eat(&t) {
            Ok(())
        } else {
            Err(Error::syntax(self.line(), format!("expected {}, found {}", what, describe(self.peek()))))
        }
    }
    fn end_stmt(&mut self) -> Result<(), Error> {
        match self.peek() {
            Tok::Newline | Tok::Semi => {
                self.next();
                Ok(())
            }
            Tok::RBrace | Tok::Eof => Ok(()),
            t => Err(Error::syntax(self.line(), format!("unexpected {} after statement", describe(t)))),
        }
    }
    fn ident(&mut self, what: &str) -> Result<String, Error> {
        match self.next() {
            Tok::Ident(s) => Ok(s),
            t => Err(Error::syntax(self.line(), format!("expected {}, found {}", what, describe(&t)))),
        }
    }

    fn block(&mut self, depth: usize) -> Result<Vec<Stmt>, Error> {
        self.expect(Tok::LBrace, "'{'")?;
        let mut out = vec![];
        self.skip_newlines();
        while self.peek() != &Tok::RBrace {
            if self.peek() == &Tok::Eof {
                return Err(Error::syntax(self.line(), "missing '}'"));
            }
            out.push(self.stmt(depth + 1)?);
            self.end_stmt()?;
            self.skip_newlines();
        }
        self.next();
        Ok(out)
    }

    fn func_rest(&mut self, name: String, depth: usize) -> Result<Rc<FuncDef>, Error> {
        self.expect(Tok::LParen, "'('")?;
        let mut params = vec![];
        while self.peek() != &Tok::RParen {
            params.push(self.ident("a parameter name")?);
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen, "')'")?;
        Ok(Rc::new(FuncDef { name, params, body: self.block(depth)? }))
    }

    fn stmt(&mut self, depth: usize) -> Result<Stmt, Error> {
        if depth > MAX_NESTING {
            return Err(Error::syntax(self.line(), "blocks nested too deeply"));
        }
        let line = self.line();
        match self.peek().clone() {
            Tok::Let => {
                self.next();
                let name = self.ident("a variable name")?;
                self.expect(Tok::Assign, "'='")?;
                Ok(Stmt::Let(name, self.expr(depth)?, line))
            }
            Tok::Fn if matches!(self.toks.get(self.pos + 1).map(|t| &t.tok), Some(Tok::Ident(_))) => {
                self.next();
                let name = self.ident("a function name")?;
                let def = self.func_rest(name.clone(), depth)?;
                Ok(Stmt::FnDecl(name, def))
            }
            Tok::If => {
                self.next();
                let mut arms = vec![];
                let mut other = None;
                loop {
                    let cond = self.expr(depth)?;
                    arms.push((cond, self.block(depth)?));
                    // `else` may follow on the next line
                    let save = self.pos;
                    self.skip_newlines();
                    if self.eat(&Tok::Else) {
                        if self.eat(&Tok::If) {
                            continue;
                        }
                        other = Some(self.block(depth)?);
                    } else {
                        self.pos = save;
                    }
                    break;
                }
                Ok(Stmt::If(arms, other))
            }
            Tok::While => {
                self.next();
                let cond = self.expr(depth)?;
                Ok(Stmt::While(cond, self.block(depth)?, line))
            }
            Tok::For => {
                self.next();
                let var = self.ident("a loop variable")?;
                self.expect(Tok::In, "'in'")?;
                let iter = self.expr(depth)?;
                Ok(Stmt::For(var, iter, self.block(depth)?, line))
            }
            Tok::Return => {
                self.next();
                if matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::RBrace | Tok::Eof) {
                    Ok(Stmt::Return(None))
                } else {
                    Ok(Stmt::Return(Some(self.expr(depth)?)))
                }
            }
            Tok::Break => {
                self.next();
                Ok(Stmt::Break(line))
            }
            Tok::Continue => {
                self.next();
                Ok(Stmt::Continue(line))
            }
            _ => {
                let e = self.expr(depth)?;
                if self.eat(&Tok::Assign) {
                    if !matches!(e, Expr::Ident(..) | Expr::Index(..) | Expr::Member(..)) {
                        return Err(Error::syntax(line, "cannot assign to this expression"));
                    }
                    Ok(Stmt::Assign(e, self.expr(depth)?, line))
                } else {
                    Ok(Stmt::Expr(e))
                }
            }
        }
    }

    // expression precedence: or < and < equality < comparison < + - < * / % < unary < postfix
    fn expr(&mut self, depth: usize) -> Result<Expr, Error> {
        if depth > MAX_NESTING {
            return Err(Error::syntax(self.line(), "expression nested too deeply"));
        }
        self.or(depth + 1)
    }
    fn or(&mut self, d: usize) -> Result<Expr, Error> {
        let mut l = self.and(d)?;
        while self.eat(&Tok::Or) {
            self.skip_newlines();
            l = Expr::Or(Box::new(l), Box::new(self.and(d)?));
        }
        Ok(l)
    }
    fn and(&mut self, d: usize) -> Result<Expr, Error> {
        let mut l = self.equality(d)?;
        while self.eat(&Tok::And) {
            self.skip_newlines();
            l = Expr::And(Box::new(l), Box::new(self.equality(d)?));
        }
        Ok(l)
    }
    fn binary(&mut self, l: Expr, op: Op, line: u32, r: Expr) -> Expr {
        Expr::Binary(op, Box::new(l), Box::new(r), line)
    }
    fn equality(&mut self, d: usize) -> Result<Expr, Error> {
        let mut l = self.comparison(d)?;
        loop {
            let (op, line) = match self.peek() {
                Tok::Eq => (Op::Eq, self.line()),
                Tok::Ne => (Op::Ne, self.line()),
                _ => return Ok(l),
            };
            self.next();
            self.skip_newlines();
            let r = self.comparison(d)?;
            l = self.binary(l, op, line, r);
        }
    }
    fn comparison(&mut self, d: usize) -> Result<Expr, Error> {
        let mut l = self.term(d)?;
        loop {
            let (op, line) = match self.peek() {
                Tok::Lt => (Op::Lt, self.line()),
                Tok::Le => (Op::Le, self.line()),
                Tok::Gt => (Op::Gt, self.line()),
                Tok::Ge => (Op::Ge, self.line()),
                _ => return Ok(l),
            };
            self.next();
            self.skip_newlines();
            let r = self.term(d)?;
            l = self.binary(l, op, line, r);
        }
    }
    fn term(&mut self, d: usize) -> Result<Expr, Error> {
        let mut l = self.factor(d)?;
        loop {
            let (op, line) = match self.peek() {
                Tok::Plus => (Op::Add, self.line()),
                Tok::Minus => (Op::Sub, self.line()),
                _ => return Ok(l),
            };
            self.next();
            self.skip_newlines();
            let r = self.factor(d)?;
            l = self.binary(l, op, line, r);
        }
    }
    fn factor(&mut self, d: usize) -> Result<Expr, Error> {
        let mut l = self.unary(d)?;
        loop {
            let (op, line) = match self.peek() {
                Tok::Star => (Op::Mul, self.line()),
                Tok::Slash => (Op::Div, self.line()),
                Tok::Percent => (Op::Rem, self.line()),
                _ => return Ok(l),
            };
            self.next();
            self.skip_newlines();
            let r = self.unary(d)?;
            l = self.binary(l, op, line, r);
        }
    }
    fn unary(&mut self, d: usize) -> Result<Expr, Error> {
        if d > MAX_NESTING * 3 {
            return Err(Error::syntax(self.line(), "expression nested too deeply"));
        }
        let line = self.line();
        match self.peek() {
            Tok::Minus => {
                self.next();
                Ok(Expr::Unary(Op::Neg, Box::new(self.unary(d + 1)?), line))
            }
            Tok::Not => {
                self.next();
                Ok(Expr::Unary(Op::Not, Box::new(self.unary(d + 1)?), line))
            }
            _ => self.postfix(d),
        }
    }
    fn postfix(&mut self, d: usize) -> Result<Expr, Error> {
        let mut e = self.primary(d)?;
        loop {
            let line = self.line();
            match self.peek() {
                Tok::LParen => {
                    self.next();
                    let args = self.list_until(Tok::RParen, d)?;
                    e = Expr::Call(Box::new(e), args, line);
                }
                Tok::LBracket => {
                    self.next();
                    self.skip_newlines();
                    let idx = self.expr(d)?;
                    self.skip_newlines();
                    self.expect(Tok::RBracket, "']'")?;
                    e = Expr::Index(Box::new(e), Box::new(idx), line);
                }
                Tok::Dot => {
                    self.next();
                    let name = self.ident("a field name")?;
                    e = Expr::Member(Box::new(e), name, line);
                }
                _ => return Ok(e),
            }
        }
    }
    fn list_until(&mut self, close: Tok, d: usize) -> Result<Vec<Expr>, Error> {
        let mut out = vec![];
        self.skip_newlines();
        while self.peek() != &close {
            out.push(self.expr(d)?);
            self.skip_newlines();
            if !self.eat(&Tok::Comma) {
                break;
            }
            self.skip_newlines();
        }
        self.skip_newlines();
        let what = if close == Tok::RParen { "')'" } else { "']'" };
        self.expect(close, what)?;
        Ok(out)
    }
    fn primary(&mut self, d: usize) -> Result<Expr, Error> {
        let line = self.line();
        match self.next() {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::True => Ok(Expr::Bool(true)),
            Tok::False => Ok(Expr::Bool(false)),
            Tok::Nil => Ok(Expr::Nil),
            Tok::Ident(s) => Ok(Expr::Ident(s, line)),
            Tok::LParen => {
                self.skip_newlines();
                let e = self.expr(d)?;
                self.skip_newlines();
                self.expect(Tok::RParen, "')'")?;
                Ok(e)
            }
            Tok::LBracket => Ok(Expr::List(self.list_until(Tok::RBracket, d)?)),
            Tok::LBrace => {
                let mut pairs = vec![];
                self.skip_newlines();
                while self.peek() != &Tok::RBrace {
                    let key = match self.next() {
                        Tok::Ident(s) | Tok::Str(s) => s,
                        t => return Err(Error::syntax(self.line(), format!("expected a map key, found {}", describe(&t)))),
                    };
                    self.expect(Tok::Colon, "':'")?;
                    self.skip_newlines();
                    pairs.push((key, self.expr(d)?));
                    self.skip_newlines();
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                    self.skip_newlines();
                }
                self.skip_newlines();
                self.expect(Tok::RBrace, "'}'")?;
                Ok(Expr::Map(pairs))
            }
            Tok::Fn => {
                let def = self.func_rest("<anonymous>".into(), d)?;
                Ok(Expr::Func(def))
            }
            t => Err(Error::syntax(line, format!("unexpected {}", describe(&t)))),
        }
    }
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Newline => "end of line".into(),
        Tok::Eof => "end of file".into(),
        Tok::Ident(s) => format!("'{}'", s),
        Tok::Num(n) => format!("number {}", n),
        Tok::Str(_) => "a string".into(),
        other => format!("{:?}", other).to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_numbers_strings_operators_and_comments() {
        let t: Vec<Tok> = lex("let x = 3.5 // note\nprint(\"a\\n\" + 'b') && x != 2").unwrap().into_iter().map(|t| t.tok).collect();
        assert_eq!(&t[..4], &[Tok::Let, Tok::Ident("x".into()), Tok::Assign, Tok::Num(3.5)]);
        assert!(t.contains(&Tok::Str("a\n".into())) && t.contains(&Tok::And) && t.contains(&Tok::Ne));
        assert_eq!(lex("#!/usr/bin/env pollen\nlet a = 1").unwrap()[0].tok, Tok::Let, "shebang is skipped");
        assert_eq!(lex("a\n\n\nb").unwrap().iter().filter(|t| t.tok == Tok::Newline).count(), 2, "blank lines collapse");
    }

    #[test]
    fn lexer_errors_have_lines() {
        assert_eq!(lex("let a = 1\nlet b = \"oops").unwrap_err().line, 2);
        assert_eq!(lex("a @ b").unwrap_err().msg, "unexpected character '@'");
        assert!(lex("\"bad \\q\"").is_err());
    }

    #[test]
    fn parses_statements_and_precedence() {
        let p = parse("let a = 1 + 2 * 3\nif a > 5 { print(a) } else if a > 1 { print(0) } else { print(1) }\nfn f(x, y) { return x }\nfor i in range(3) { continue }").unwrap();
        assert_eq!(p.len(), 4);
        match &p[0] {
            Stmt::Let(_, Expr::Binary(Op::Add, _, r, _), _) => assert!(matches!(**r, Expr::Binary(Op::Mul, ..))),
            other => panic!("{:?}", other),
        }
        assert!(matches!(&p[1], Stmt::If(arms, Some(_)) if arms.len() == 2));
    }

    #[test]
    fn else_may_start_the_next_line_and_continuations_work() {
        assert!(parse("if x {\n}\nelse {\n}").is_ok());
        assert!(parse("let a = 1 +\n  2").is_ok());
        assert!(parse("let l = [\n  1,\n  2,\n]\nlet m = {\n  a: 1,\n  \"b c\": 2\n}\nf(\n  1,\n  2\n)").is_ok());
    }

    #[test]
    fn syntax_errors_are_clear() {
        for (src, line, needle) in [("let = 3", 1, "variable name"), ("if x { print(1)", 1, "missing '}'"), ("let a = 1\nlet b = )", 2, "unexpected"), ("f(1 2)", 1, "')'"), ("3 = 4", 1, "cannot assign"), ("let a = 1 let b = 2", 1, "after statement")] {
            let e = parse(src).unwrap_err();
            assert_eq!(e.line, line, "{}", src);
            assert!(e.msg.contains(needle), "{}: {}", src, e.msg);
        }
    }

    #[test]
    fn deep_nesting_is_rejected_not_a_stack_overflow() {
        let src = format!("let a = {}1{}", "(".repeat(5000), ")".repeat(5000));
        assert!(parse(&src).is_err());
        let src = format!("{}{}", "if true {".repeat(5000), "}".repeat(5000));
        assert!(parse(&src).is_err());
        let src = format!("let a = {}1", "-".repeat(5000));
        assert!(parse(&src).is_err());
    }
}
