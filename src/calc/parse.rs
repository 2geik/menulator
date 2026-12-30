//! İfade ağacı → sözdizim ağacı. Öncelik sırası fx-991EX kılavuzundaki gibidir:
//! parantez/fonksiyon → sonekler ve üs → kesir → (−) → birim dönüşümü →
//! ×'sız çarpım → nPr/nCr/∠ → ×÷ → +−.

use crate::expr::*;
use crate::num::ErrKind;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Npr,
    Ncr,
    Ang,
}

#[derive(Debug)]
pub enum K {
    Num(BigRational),
    Pi,
    E,
    I,
    Var(Var),
    Ans,
    Ran,
    Const(u8),
    Neg(Box<Ast>),
    Bin(Op, Box<Ast>, Box<Ast>),
    Post(Tok, Box<Ast>),
    Pow(Box<Ast>, Box<Ast>),
    Sci(Box<Ast>, Box<Ast>),
    Conv(u8, Box<Ast>),
    Fun(Fun, Vec<Ast>),
    /// Mixed, Sqrt, Root, Int, …
    Tpl(Tpl, Vec<Ast>),
}

#[derive(Debug)]
pub struct Ast {
    pub k: K,
    /// `Parsed::pos` içindeki imleç konumu (hata yerini göstermek için)
    pub pos: usize,
}

#[derive(Debug)]
pub struct Parsed {
    pub ast: Ast,
    pub pos: Vec<Cursor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalcErr {
    pub kind: ErrKind,
    pub at: Option<Cursor>,
}
impl From<ErrKind> for CalcErr {
    fn from(kind: ErrKind) -> Self {
        CalcErr { kind, at: None }
    }
}

type PR<T> = Result<T, CalcErr>;

struct Parser<'a> {
    row: &'a [Node],
    i: usize,
    path: Vec<(usize, usize)>,
    /// Satırın kök satırdaki başlangıcı (":" ve "=" ile bölünmüş ifadeler)
    off: usize,
    pos: &'a mut Vec<Cursor>,
}

/// `row[from..to]` aralığını ayrıştırır.
pub fn parse(row: &Row, from: usize, to: usize) -> PR<Parsed> {
    let mut pos = vec![];
    let mut p = Parser { row: &row[from..to], i: 0, path: vec![], off: from, pos: &mut pos };
    let ast = p.whole()?;
    Ok(Parsed { ast, pos })
}

impl<'a> Parser<'a> {
    fn cursor(&self, i: usize) -> Cursor {
        Cursor { path: self.path.clone(), pos: self.off + i }
    }
    fn err<T>(&self) -> PR<T> {
        self.err_kind(ErrKind::Syntax)
    }
    fn err_kind<T>(&self, kind: ErrKind) -> PR<T> {
        Err(CalcErr { kind, at: Some(self.cursor(self.i)) })
    }
    fn mk(&mut self, k: K, i: usize) -> Ast {
        self.pos.push(self.cursor(i));
        Ast { k, pos: self.pos.len() - 1 }
    }
    fn tok(&self) -> Option<Tok> {
        match self.row.get(self.i) {
            Some(Node::T(t)) => Some(*t),
            _ => None,
        }
    }
    fn whole(&mut self) -> PR<Ast> {
        let a = self.sum()?;
        if self.i < self.row.len() { self.err() } else { Ok(a) }
    }

    fn sum(&mut self) -> PR<Ast> {
        let mut a = self.product()?;
        loop {
            let op = match self.tok() {
                Some(Tok::Add) => Op::Add,
                Some(Tok::Sub) => Op::Sub,
                _ => return Ok(a),
            };
            a = self.bin(op, a, Self::product)?;
        }
    }
    fn bin(&mut self, op: Op, a: Ast, next: fn(&mut Self) -> PR<Ast>) -> PR<Ast> {
        let at = self.i;
        self.i += 1;
        let b = next(self)?;
        Ok(self.mk(K::Bin(op, Box::new(a), Box::new(b)), at))
    }
    fn product(&mut self) -> PR<Ast> {
        let mut a = self.perm()?;
        loop {
            let op = match self.tok() {
                Some(Tok::Mul) => Op::Mul,
                Some(Tok::Div) => Op::Div,
                _ => return Ok(a),
            };
            a = self.bin(op, a, Self::perm)?;
        }
    }
    fn perm(&mut self) -> PR<Ast> {
        let mut a = self.implicit()?;
        loop {
            let op = match self.tok() {
                Some(Tok::Npr) => Op::Npr,
                Some(Tok::Ncr) => Op::Ncr,
                Some(Tok::Ang) => Op::Ang,
                _ => return Ok(a),
            };
            a = self.bin(op, a, Self::implicit)?;
        }
    }
    fn starts_operand(&self) -> bool {
        match self.row.get(self.i) {
            Some(Node::T(t)) => matches!(
                t,
                Tok::Digit(_)
                    | Tok::Dot
                    | Tok::LParen
                    | Tok::Var(_)
                    | Tok::Pi
                    | Tok::E
                    | Tok::I
                    | Tok::Ans
                    | Tok::Ran
                    | Tok::Fun(_)
                    | Tok::Const(_)
            ),
            Some(Node::B(t, _)) => !matches!(t, Tpl::Pow | Tpl::Sci),
            _ => false,
        }
    }
    fn implicit(&mut self) -> PR<Ast> {
        let mut a = self.conv()?;
        while self.starts_operand() {
            let at = self.i;
            let b = self.conv()?;
            a = self.mk(K::Bin(Op::Mul, Box::new(a), Box::new(b)), at);
        }
        Ok(a)
    }
    fn conv(&mut self) -> PR<Ast> {
        let mut a = self.negated()?;
        while let Some(Tok::Conv(c)) = self.tok() {
            a = self.mk(K::Conv(c, Box::new(a)), self.i);
            self.i += 1;
        }
        Ok(a)
    }
    fn negated(&mut self) -> PR<Ast> {
        match self.tok() {
            // İşlenen beklenen yerde − tuşu da işaret sayılır.
            Some(Tok::Neg | Tok::Sub) => {
                let at = self.i;
                self.i += 1;
                let a = self.negated()?;
                Ok(self.mk(K::Neg(Box::new(a)), at))
            }
            Some(Tok::Add) => {
                self.i += 1;
                self.negated()
            }
            _ => self.postfix(),
        }
    }
    fn postfix(&mut self) -> PR<Ast> {
        let mut a = self.primary()?;
        loop {
            let at = self.i;
            match self.row.get(self.i) {
                Some(Node::T(
                    t @ (Tok::Sq
                    | Tok::Cube
                    | Tok::Inv
                    | Tok::Fact
                    | Tok::Pct
                    | Tok::UDeg
                    | Tok::URad
                    | Tok::UGra
                    | Tok::Eng(_)),
                )) => {
                    self.i += 1;
                    a = self.mk(K::Post(*t, Box::new(a)), at);
                }
                Some(Node::B(t @ (Tpl::Pow | Tpl::Sci), s)) => {
                    let e = self.slot(at, 0, &s[0])?;
                    self.i += 1;
                    let (a0, e) = (Box::new(a), Box::new(e));
                    a = self.mk(if *t == Tpl::Pow { K::Pow(a0, e) } else { K::Sci(a0, e) }, at);
                }
                _ => return Ok(a),
            }
        }
    }
    fn slot(&mut self, node: usize, slot: usize, row: &[Node]) -> PR<Ast> {
        let mut path = self.path.clone();
        path.push((self.off + node, slot));
        Parser { row, i: 0, path, off: 0, pos: self.pos }.whole()
    }

    /// Ondalık sayı; rakam yoksa None
    fn number(&mut self) -> PR<Option<BigRational>> {
        let (mut n, mut den, mut dot, mut any) = (BigInt::zero(), BigInt::one(), false, false);
        while let Some(t) = self.tok() {
            match t {
                Tok::Digit(d) if d < 10 => {
                    n = n * 10 + d;
                    if dot {
                        den *= 10;
                    }
                    any = true;
                }
                Tok::Dot if !dot => dot = true,
                Tok::Dot => return self.err(),
                _ => break,
            }
            self.i += 1;
        }
        if !any {
            return if dot { self.err() } else { Ok(None) };
        }
        Ok(Some(BigRational::new(n, den)))
    }

    fn primary(&mut self) -> PR<Ast> {
        let at = self.i;
        if let Some(n) = self.number()? {
            let mut v = n;
            if self.tok() == Some(Tok::Dms) {
                // D°M°S°
                self.i += 1;
                for unit in [60, 3600] {
                    let save = self.i;
                    let Some(part) = self.number()? else { break };
                    if self.tok() != Some(Tok::Dms) {
                        self.i = save;
                        return self.err();
                    }
                    self.i += 1;
                    v += part / BigRational::from_integer(unit.into());
                }
            }
            return Ok(self.mk(K::Num(v), at));
        }
        match self.row.get(self.i) {
            Some(Node::T(t)) => {
                let k = match t {
                    Tok::Pi => K::Pi,
                    Tok::E => K::E,
                    Tok::I => K::I,
                    Tok::Ans => K::Ans,
                    Tok::Ran => K::Ran,
                    Tok::Var(v) => K::Var(*v),
                    Tok::Const(c) => K::Const(*c),
                    Tok::LParen => {
                        self.i += 1;
                        let a = self.sum()?;
                        self.close()?;
                        return Ok(a);
                    }
                    Tok::Fun(f) => {
                        self.i += 1;
                        let mut args = vec![self.sum()?];
                        while self.tok() == Some(Tok::Comma) {
                            self.i += 1;
                            args.push(self.sum()?);
                        }
                        let ok = match f {
                            Fun::RanInt | Fun::Pol | Fun::Rec => args.len() == 2,
                            Fun::Log => args.len() <= 2,
                            _ => args.len() == 1,
                        };
                        if !ok {
                            return self.err();
                        }
                        self.close()?;
                        return Ok(self.mk(K::Fun(*f, args), at));
                    }
                    _ => return self.err(),
                };
                self.i += 1;
                Ok(self.mk(k, at))
            }
            Some(Node::B(t, slots)) if !matches!(t, Tpl::Pow | Tpl::Sci) => {
                let mut args = Vec::with_capacity(slots.len());
                for (s, r) in slots.iter().enumerate() {
                    args.push(self.slot(at, s, r)?);
                }
                self.i += 1;
                Ok(self.mk(K::Tpl(*t, args), at))
            }
            _ => self.err(),
        }
    }
    /// Satır sonundaki ")" yazılmayabilir.
    fn close(&mut self) -> PR<()> {
        match self.tok() {
            Some(Tok::RParen) => {
                self.i += 1;
                Ok(())
            }
            None if self.i >= self.row.len() => Ok(()),
            _ => self.err(),
        }
    }
}
