//! Base-N modu: 32 bit işaretli tamsayı aritmetiği.

use crate::expr::*;
use crate::num::{C, ErrKind, Num};
use crate::parse::CalcErr;

type PR = Result<i64, CalcErr>;

struct P<'a> {
    row: &'a [Node],
    i: usize,
    base: u8,
    vars: &'a [C; 9],
    ans: &'a C,
}

pub fn eval(row: &[Node], base: u8, vars: &[C; 9], ans: &C) -> Result<i32, CalcErr> {
    let mut p = P { row, i: 0, base, vars, ans };
    let v = p.or()?;
    if p.i < row.len() {
        return p.err(ErrKind::Syntax);
    }
    Ok(v as i32)
}

pub fn format(v: i32, base: u8) -> String {
    let (s, group) = match base {
        10 => return v.to_string().replace('-', "−"),
        16 => return format!("{:X}", v as u32),
        8 => return format!("{:o}", v as u32),
        _ => (format!("{:b}", v as u32), 4),
    };
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % group == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

impl P<'_> {
    fn err<T>(&self, kind: ErrKind) -> Result<T, CalcErr> {
        Err(CalcErr { kind, at: Some(Cursor { path: vec![], pos: self.i }) })
    }
    fn tok(&self) -> Option<Tok> {
        match self.row.get(self.i) {
            Some(Node::T(t)) => Some(*t),
            _ => None,
        }
    }
    fn fit(&self, v: i64) -> PR {
        if i32::try_from(v).is_ok() { Ok(v) } else { self.err(ErrKind::Math) }
    }
    fn or(&mut self) -> PR {
        let mut a = self.and()?;
        while let Some(t @ (Tok::Or | Tok::Xor | Tok::Xnor)) = self.tok() {
            self.i += 1;
            let b = self.and()?;
            a = match t {
                Tok::Or => a | b,
                Tok::Xor => a ^ b,
                _ => !(a ^ b),
            };
        }
        Ok(a)
    }
    fn and(&mut self) -> PR {
        let mut a = self.sum()?;
        while self.tok() == Some(Tok::And) {
            self.i += 1;
            a &= self.sum()?;
        }
        Ok(a)
    }
    fn sum(&mut self) -> PR {
        let mut a = self.product()?;
        while let Some(t @ (Tok::Add | Tok::Sub)) = self.tok() {
            self.i += 1;
            let b = self.product()?;
            a = self.fit(if t == Tok::Add { a + b } else { a - b })?;
        }
        Ok(a)
    }
    fn product(&mut self) -> PR {
        let mut a = self.unary()?;
        while let Some(t @ (Tok::Mul | Tok::Div)) = self.tok() {
            self.i += 1;
            let b = self.unary()?;
            if t == Tok::Div && b == 0 {
                return self.err(ErrKind::Math);
            }
            a = self.fit(if t == Tok::Mul { a * b } else { a / b })?;
        }
        Ok(a)
    }
    fn unary(&mut self) -> PR {
        match self.tok() {
            Some(Tok::Neg | Tok::Sub) => {
                self.i += 1;
                let v = self.unary()?;
                self.fit(-v)
            }
            _ => self.primary(),
        }
    }
    fn primary(&mut self) -> PR {
        let mut base = self.base;
        if let Some(Tok::Base(b)) = self.tok() {
            base = b;
            self.i += 1;
            if !matches!(self.tok(), Some(Tok::Digit(_))) {
                return self.err(ErrKind::Syntax);
            }
        }
        match self.tok() {
            Some(Tok::Digit(_)) => {
                let mut v: i64 = 0;
                while let Some(Tok::Digit(d)) = self.tok() {
                    if d >= base {
                        return self.err(ErrKind::Syntax);
                    }
                    v = v * base as i64 + d as i64;
                    if v > u32::MAX as i64 {
                        return self.err(ErrKind::Math);
                    }
                    self.i += 1;
                }
                // Ondalık dışındaki tabanlarda 80000000…FFFFFFFF negatif sayılardır.
                if base != 10 { Ok(v as u32 as i32 as i64) } else { self.fit(v) }
            }
            Some(Tok::LParen) => {
                self.i += 1;
                self.group()
            }
            Some(Tok::Fun(f @ (Fun::Neg | Fun::Not))) => {
                self.i += 1;
                let v = self.group()?;
                if f == Fun::Not { Ok(!v) } else { self.fit(-v) }
            }
            Some(t @ (Tok::Var(_) | Tok::Ans)) => {
                let c = if let Tok::Var(v) = t { &self.vars[v as usize] } else { self.ans };
                match c.real().ok().and_then(Num::as_i64) {
                    Some(v) if i32::try_from(v).is_ok() => {
                        self.i += 1;
                        Ok(v)
                    }
                    _ => self.err(ErrKind::Math),
                }
            }
            _ => self.err(ErrKind::Syntax),
        }
    }
    fn group(&mut self) -> PR {
        let v = self.or()?;
        match self.tok() {
            Some(Tok::RParen) => self.i += 1,
            None if self.i >= self.row.len() => {}
            _ => return self.err(ErrKind::Syntax),
        }
        Ok(v)
    }
}
