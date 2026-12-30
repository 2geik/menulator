//! Ders kitabı gösterimli ifade ağacı ve imleçle düzenleme.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fun {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
    Ln,
    Log,
    Rnd,
    RanInt,
    Pol,
    Rec,
    Arg,
    Conjg,
    ReP,
    ImP,
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Var {
    A,
    B,
    C,
    D,
    E,
    F,
    M,
    X,
    Y,
}
pub const VARS: [Var; 9] =
    [Var::A, Var::B, Var::C, Var::D, Var::E, Var::F, Var::M, Var::X, Var::Y];
impl Var {
    pub fn name(self) -> &'static str {
        ["A", "B", "C", "D", "E", "F", "M", "x", "y"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    /// 0–15 (10 ve üstü yalnızca Base-N'de)
    Digit(u8),
    Dot,
    Add,
    Sub,
    Mul,
    Div,
    /// (−) tuşu
    Neg,
    LParen,
    RParen,
    Comma,
    Colon,
    Eq,
    Var(Var),
    Pi,
    E,
    I,
    Ans,
    Ran,
    Fun(Fun),
    Sq,
    Cube,
    Inv,
    Fact,
    Pct,
    /// ° (derece-dakika-saniye)
    Dms,
    UDeg,
    URad,
    UGra,
    Npr,
    Ncr,
    Ang,
    /// Mühendislik öneki, 10'un kuvveti
    Eng(i8),
    Conv(u8),
    Const(u8),
    And,
    Or,
    Xor,
    Xnor,
    /// Base-N'de d/h/b/o öneki (taban)
    Base(u8),
    ToPolar,
    ToRect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tpl {
    Frac,
    Mixed,
    Sqrt,
    Cbrt,
    /// [derece, kök içi]
    Root,
    /// Öncesindeki terimin üssü
    Pow,
    /// ×10^[ ]
    Sci,
    Exp10,
    ExpE,
    /// [taban, argüman]
    LogB,
    Abs,
    /// [f, alt, üst]
    Int,
    /// [f, x₀]
    Diff,
    /// [f, alt, üst]
    Sum,
}
impl Tpl {
    pub fn slots(self) -> usize {
        match self {
            Tpl::Mixed | Tpl::Int | Tpl::Sum => 3,
            Tpl::Frac | Tpl::Root | Tpl::LogB | Tpl::Diff => 2,
            _ => 1,
        }
    }
    fn vertical(self, slot: usize, up: bool) -> Option<usize> {
        match (self, slot, up) {
            (Tpl::Frac, 0, false) => Some(1),
            (Tpl::Frac, 1, true) => Some(0),
            (Tpl::Mixed, 0, false) | (Tpl::Mixed, 1, false) => Some(2),
            (Tpl::Mixed, 0, true) | (Tpl::Mixed, 2, true) => Some(1),
            (Tpl::Root, 0, false) | (Tpl::LogB, 0, true) => Some(1),
            (Tpl::Root, 1, true) | (Tpl::LogB, 1, false) => Some(0),
            (Tpl::Int | Tpl::Sum, 0 | 2, false) => Some(1),
            (Tpl::Int | Tpl::Sum, 0 | 1, true) => Some(2),
            (Tpl::Diff, 0, false) => Some(1),
            (Tpl::Diff, 1, true) => Some(0),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    T(Tok),
    B(Tpl, Vec<Row>),
    /// Yalnızca sonuçlarda: düz metin
    Txt(String),
    /// Yalnızca sonuçlarda: üstü çizgili devreden basamaklar
    Over(String),
}
pub type Row = Vec<Node>;

impl Node {
    pub fn tpl(t: Tpl) -> Node {
        Node::B(t, vec![vec![]; t.slots()])
    }
}

/// `path`: (satırdaki düğüm, düğümün yuvası) zinciri; `pos`: en içteki satırdaki konum.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Cursor {
    pub path: Vec<(usize, usize)>,
    pub pos: usize,
}

pub fn row_at<'a>(root: &'a Row, path: &[(usize, usize)]) -> &'a Row {
    path.iter().fold(root, |r, (i, s)| match &r[*i] {
        Node::B(_, slots) => &slots[*s],
        _ => unreachable!("geçersiz imleç yolu"),
    })
}
fn row_mut<'a>(root: &'a mut Row, path: &[(usize, usize)]) -> &'a mut Row {
    path.iter().fold(root, |r, (i, s)| match &mut r[*i] {
        Node::B(_, slots) => &mut slots[*s],
        _ => unreachable!("geçersiz imleç yolu"),
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Editor {
    pub row: Row,
    pub cur: Cursor,
}

impl Editor {
    pub fn at_end(row: Row) -> Self {
        let pos = row.len();
        Editor { row, cur: Cursor { path: vec![], pos } }
    }
    pub fn at_start(row: Row) -> Self {
        Editor { row, cur: Cursor::default() }
    }
    pub fn is_empty(&self) -> bool {
        self.row.is_empty()
    }
    fn here(&self) -> &Row {
        row_at(&self.row, &self.cur.path)
    }
    fn here_mut(&mut self) -> &mut Row {
        row_mut(&mut self.row, &self.cur.path)
    }
    fn tpl_of(&self, depth: usize) -> Tpl {
        let (i, _) = self.cur.path[depth];
        match &row_at(&self.row, &self.cur.path[..depth])[i] {
            Node::B(t, _) => *t,
            _ => unreachable!(),
        }
    }

    pub fn insert(&mut self, n: Node) {
        let p = self.cur.pos;
        self.here_mut().insert(p, n);
        self.cur.pos += 1;
    }

    /// İmleçten önceki tek terimin başlangıcı (kesir tuşu bunu paya alır)
    fn term_start(&self) -> usize {
        let r = self.here();
        let mut i = self.cur.pos;
        // sonek işleçleri
        while i > 0
            && matches!(
                r[i - 1],
                Node::T(
                    Tok::Sq
                        | Tok::Cube
                        | Tok::Inv
                        | Tok::Fact
                        | Tok::Pct
                        | Tok::Dms
                        | Tok::UDeg
                        | Tok::URad
                        | Tok::UGra
                        | Tok::Eng(_)
                ) | Node::B(Tpl::Pow | Tpl::Sci, _)
            )
        {
            i -= 1;
        }
        if i == 0 {
            return self.cur.pos;
        }
        match &r[i - 1] {
            Node::T(Tok::Digit(_) | Tok::Dot) => {
                while i > 0 && matches!(r[i - 1], Node::T(Tok::Digit(_) | Tok::Dot | Tok::Dms)) {
                    i -= 1;
                }
                i
            }
            Node::T(Tok::RParen) => {
                let mut depth = 0;
                while i > 0 {
                    i -= 1;
                    match r[i] {
                        Node::T(Tok::RParen) => depth += 1,
                        Node::T(Tok::LParen | Tok::Fun(_)) => {
                            depth -= 1;
                            if depth == 0 {
                                return i;
                            }
                        }
                        _ => {}
                    }
                }
                self.cur.pos
            }
            Node::T(
                Tok::Var(_) | Tok::Pi | Tok::E | Tok::I | Tok::Ans | Tok::Ran | Tok::Const(_),
            )
            | Node::B(..) => i - 1,
            _ => self.cur.pos,
        }
    }
    /// İmleçten sonraki tek terimin sonu (INS modu)
    fn term_end(&self) -> usize {
        let r = self.here();
        let i = self.cur.pos;
        match r.get(i) {
            Some(Node::T(Tok::Digit(_) | Tok::Dot)) => {
                r[i..].iter().take_while(|n| matches!(n, Node::T(Tok::Digit(_) | Tok::Dot))).count()
                    + i
            }
            Some(Node::T(Tok::LParen | Tok::Fun(_))) => {
                let mut d = 0;
                for (j, n) in r.iter().enumerate().skip(i) {
                    match n {
                        Node::T(Tok::LParen | Tok::Fun(_)) => d += 1,
                        Node::T(Tok::RParen) => d -= 1,
                        _ => {}
                    }
                    if d == 0 {
                        return j + 1;
                    }
                }
                r.len()
            }
            Some(_) => i + 1,
            None => i,
        }
    }

    /// Şablon ekler ve imleci uygun yuvaya götürür. `wrap`: INS ile sağdaki terimi içine al.
    pub fn insert_tpl(&mut self, t: Tpl, wrap: bool) {
        let mut node = Node::tpl(t);
        let Node::B(_, slots) = &mut node else { unreachable!() };
        let pos = self.cur.pos;
        let mut slot = 0;
        if wrap {
            let end = self.term_end();
            let target = if t == Tpl::Root || t == Tpl::LogB { 1 } else { 0 };
            slots[target] = self.here_mut().drain(pos..end).collect();
        } else if t == Tpl::Frac {
            let start = self.term_start();
            if start < pos {
                slots[0] = self.here_mut().drain(start..pos).collect();
                self.cur.pos = start;
                slot = 1;
            }
        }
        let p = self.cur.pos;
        self.here_mut().insert(p, node);
        self.cur.path.push((p, slot));
        self.cur.pos = 0;
    }

    pub fn delete(&mut self) {
        let p = self.cur.pos;
        if p > 0 {
            if let Node::B(_, slots) = &self.here()[p - 1]
                && slots.iter().any(|s| !s.is_empty())
            {
                // Dolu şablon: içine gir, son dolu yuvadan silmeye devam et
                let s = slots.iter().rposition(|s| !s.is_empty()).unwrap();
                let len = slots[s].len();
                self.cur.path.push((p - 1, s));
                self.cur.pos = len;
                return self.delete();
            }
            self.here_mut().remove(p - 1);
            self.cur.pos -= 1;
        } else if let Some((i, s)) = self.cur.path.pop() {
            // Yuvanın başında: şablonu çöz, içeriğini satıra bırak
            let row = self.here_mut();
            let Node::B(_, slots) = row.remove(i) else { unreachable!() };
            let before: usize = slots[..s].iter().map(|r| r.len()).sum();
            let flat: Vec<Node> = slots.into_iter().flatten().collect();
            row.splice(i..i, flat);
            self.cur.pos = i + before;
        } else if !self.row.is_empty() {
            // En baştayken sağdakini sil
            self.row.remove(0);
        }
    }

    pub fn left(&mut self) -> bool {
        if self.cur.pos > 0 {
            let p = self.cur.pos - 1;
            if let Node::B(_, slots) = &self.here()[p] {
                let s = slots.len() - 1;
                let len = slots[s].len();
                self.cur.path.push((p, s));
                self.cur.pos = len;
            } else {
                self.cur.pos = p;
            }
            return true;
        }
        let Some((i, s)) = self.cur.path.pop() else { return false };
        if s > 0 {
            self.cur.path.push((i, s - 1));
            self.cur.pos = self.here().len();
        } else {
            self.cur.pos = i;
        }
        true
    }
    pub fn right(&mut self) -> bool {
        let p = self.cur.pos;
        if p < self.here().len() {
            if let Node::B(..) = &self.here()[p] {
                self.cur.path.push((p, 0));
                self.cur.pos = 0;
            } else {
                self.cur.pos += 1;
            }
            return true;
        }
        let Some((i, s)) = self.cur.path.pop() else { return false };
        let Node::B(t, _) = &self.here()[i] else { unreachable!() };
        if s + 1 < t.slots() {
            self.cur.path.push((i, s + 1));
            self.cur.pos = 0;
        } else {
            self.cur.pos = i + 1;
        }
        true
    }
    pub fn vertical(&mut self, up: bool) -> bool {
        for d in (0..self.cur.path.len()).rev() {
            let (i, s) = self.cur.path[d];
            let t = self.tpl_of(d);
            if let Some(to) = t.vertical(s, up) {
                self.cur.path.truncate(d);
                self.cur.path.push((i, to));
                self.cur.pos = self.here().len();
                return true;
            }
            if !up && matches!(t, Tpl::Pow | Tpl::Sci | Tpl::Exp10 | Tpl::ExpE) {
                self.cur.path.truncate(d);
                self.cur.pos = i + 1;
                return true;
            }
        }
        // İmleç bir şablonun hemen yanındayken yukarı/aşağı ile içine gir
        let end = if up { 0 } else { self.here().len() };
        if self.cur.path.is_empty() && self.cur.pos != end {
            self.cur.pos = end;
            return true;
        }
        false
    }
}

/// İfadede geçen değişkenler (A…y sırasıyla)
pub fn vars_in(row: &Row) -> Vec<Var> {
    fn walk(r: &Row, bound: bool, out: &mut [bool; 9]) {
        for n in r {
            match n {
                Node::T(Tok::Var(v)) if !(bound && *v == Var::X) => out[*v as usize] = true,
                Node::B(t, slots) => {
                    for (i, s) in slots.iter().enumerate() {
                        let b = i == 0 && matches!(t, Tpl::Int | Tpl::Diff | Tpl::Sum);
                        walk(s, bound || b, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut f = [false; 9];
    walk(row, false, &mut f);
    VARS.into_iter().filter(|v| f[*v as usize]).collect()
}
