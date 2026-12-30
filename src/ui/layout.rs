//! `Row` ağacını ders kitabı düzeninde yerleştirir ve çizer.
//! Koordinatlar: x sağa, y aşağı; taban çizgisi y = 0.

use super::theme::{Face, Rgb, font};
use calc::expr::*;
use calc::format::ENG_SYMS;
use calc::tables::{CONSTS, CONVS};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::*;
use objc2_foundation::*;

#[derive(Clone, Debug)]
enum Op {
    Text(f64, f64, String, Face, f64),
    Line(f64, f64, f64, f64, f64),
    /// Boş yuva
    Slot(f64, f64, f64, f64),
    Caret(f64, f64, f64),
    /// x, üst, alt, genişlik, sol mu
    Paren(f64, f64, f64, f64, bool),
}

#[derive(Clone, Debug, Default)]
pub struct Block {
    pub w: f64,
    pub asc: f64,
    pub desc: f64,
    /// İmlecin x konumu
    pub caret: Option<f64>,
    ops: Vec<Op>,
}

type Attrs = Retained<NSDictionary<NSAttributedStringKey, AnyObject>>;
fn attrs(f: &NSFont, c: &NSColor) -> Attrs {
    let (f, c): (&AnyObject, &AnyObject) = (f.as_ref(), c.as_ref());
    unsafe {
        NSDictionary::from_slices(&[NSFontAttributeName, NSForegroundColorAttributeName], &[f, c])
    }
}

pub fn measure(s: &str, face: Face, size: f64) -> f64 {
    let a = attrs(&font(face, size), &NSColor::blackColor());
    unsafe { NSString::from_str(s).sizeWithAttributes(Some(&a)) }.width
}
/// Taban çizgisi `y`'de olacak şekilde yazar (ters çevrilmiş görünümde).
pub fn draw_text(s: &str, x: f64, y: f64, face: Face, size: f64, color: &NSColor) {
    let f = font(face, size);
    let a = attrs(&f, color);
    let p = NSPoint::new(x, y - f.ascender());
    unsafe { NSString::from_str(s).drawAtPoint_withAttributes(p, Some(&a)) };
}
pub fn fill_round(r: NSRect, radius: f64, c: &NSColor) {
    c.setFill();
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius).fill();
}

impl Block {
    fn text(s: &str, face: Face, size: f64) -> Block {
        Block {
            w: measure(s, face, size),
            asc: size * 0.76,
            desc: size * 0.2,
            caret: None,
            ops: vec![Op::Text(0.0, 0.0, s.into(), face, size)],
        }
    }
    fn space(w: f64) -> Block {
        Block { w, ..Default::default() }
    }
    fn put(&mut self, b: Block, dx: f64, dy: f64) {
        self.asc = self.asc.max(b.asc - dy);
        self.desc = self.desc.max(b.desc + dy);
        self.w = self.w.max(dx + b.w);
        if let Some(c) = b.caret {
            self.caret = Some(c + dx);
        }
        self.ops.extend(b.ops.into_iter().map(|o| match o {
            Op::Text(x, y, s, f, z) => Op::Text(x + dx, y + dy, s, f, z),
            Op::Line(a, b, c, d, w) => Op::Line(a + dx, b + dy, c + dx, d + dy, w),
            Op::Slot(x, y, w, h) => Op::Slot(x + dx, y + dy, w, h),
            Op::Caret(x, a, b) => Op::Caret(x + dx, a + dy, b + dy),
            Op::Paren(x, a, b, w, l) => Op::Paren(x + dx, a + dy, b + dy, w, l),
        }));
    }
    fn append(&mut self, b: Block) {
        let x = self.w;
        self.put(b, x, 0.0);
    }
    fn paren(asc: f64, desc: f64, size: f64, left: bool) -> Block {
        let w = size * 0.26;
        Block {
            w: w + size * 0.08,
            asc,
            desc,
            caret: None,
            ops: vec![Op::Paren(size * 0.04, -asc, desc, w, left)],
        }
    }
    fn wrapped(self, size: f64) -> Block {
        let (a, d) = (self.asc.max(size * 0.76), self.desc.max(size * 0.18));
        let mut b = Block::paren(a, d, size, true);
        b.append(self);
        b.append(Block::paren(a, d, size, false));
        b
    }

    /// (x, y): sol kenar ve taban çizgisi
    pub fn draw(&self, x0: f64, y0: f64, ink: Rgb, dim: Rgb) {
        let color = ink.ns();
        for o in &self.ops {
            match o {
                Op::Text(x, y, s, f, z) => draw_text(s, x0 + x, y0 + y, *f, *z, &color),
                Op::Line(a, b, c, d, w) => {
                    color.setStroke();
                    let p = NSBezierPath::bezierPath();
                    p.setLineWidth(*w);
                    p.moveToPoint(NSPoint::new(x0 + a, y0 + b));
                    p.lineToPoint(NSPoint::new(x0 + c, y0 + d));
                    p.stroke();
                }
                Op::Slot(x, y, w, h) => {
                    dim.ns().setStroke();
                    let r = NSRect::new(NSPoint::new(x0 + x, y0 + y), NSSize::new(*w, *h));
                    let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, 1.5, 1.5);
                    p.setLineWidth(1.0);
                    p.stroke();
                }
                Op::Caret(x, a, b) => {
                    let r = NSRect::new(
                        NSPoint::new(x0 + x - 0.75, y0 + a),
                        NSSize::new(2.0, b - a),
                    );
                    fill_round(r, 1.0, &NSColor::controlAccentColor());
                }
                Op::Paren(x, a, b, w, left) => {
                    color.setStroke();
                    let (open, bulge) = if *left { (x + w, *x) } else { (*x, x + w) };
                    let p = NSBezierPath::bezierPath();
                    p.setLineWidth((w * 0.28).max(1.0));
                    let h = b - a;
                    p.moveToPoint(NSPoint::new(x0 + open, y0 + a));
                    p.curveToPoint_controlPoint1_controlPoint2(
                        NSPoint::new(x0 + open, y0 + b),
                        NSPoint::new(x0 + bulge - (open - bulge) * 0.25, y0 + a + h * 0.3),
                        NSPoint::new(x0 + bulge - (open - bulge) * 0.25, y0 + b - h * 0.3),
                    );
                    p.stroke();
                }
            }
        }
    }
}

pub fn fun_name(f: Fun) -> (&'static str, bool) {
    // (ad, üstünde ⁻¹ var mı)
    match f {
        Fun::Sin => ("sin", false),
        Fun::Cos => ("cos", false),
        Fun::Tan => ("tan", false),
        Fun::Asin => ("sin", true),
        Fun::Acos => ("cos", true),
        Fun::Atan => ("tan", true),
        Fun::Sinh => ("sinh", false),
        Fun::Cosh => ("cosh", false),
        Fun::Tanh => ("tanh", false),
        Fun::Asinh => ("sinh", true),
        Fun::Acosh => ("cosh", true),
        Fun::Atanh => ("tanh", true),
        Fun::Ln => ("ln", false),
        Fun::Log => ("log", false),
        Fun::Rnd => ("Rnd", false),
        Fun::RanInt => ("RanInt#", false),
        Fun::Pol => ("Pol", false),
        Fun::Rec => ("Rec", false),
        Fun::Arg => ("Arg", false),
        Fun::Conjg => ("Conjg", false),
        Fun::ReP => ("ReP", false),
        Fun::ImP => ("ImP", false),
        Fun::Neg => ("Neg", false),
        Fun::Not => ("Not", false),
    }
}

fn sup(s: &str, size: f64) -> Block {
    let mut b = Block::default();
    b.put(Block::text(s, Face::Sans, size * 0.62), size * 0.03, -size * 0.38);
    b
}

fn tok(t: Tok, size: f64) -> Block {
    let sans = |s: &str| Block::text(s, Face::Sans, size);
    let math = |s: &str| {
        let mut b = Block::text(s, Face::Math, size * 1.1);
        b.w += size * 0.06;
        b
    };
    let small = |s: &str| Block::text(s, Face::Bold, size * 0.7);
    let spaced = |s: &str| {
        let mut b = Block::space(size * 0.1);
        b.append(sans(s));
        b.w += size * 0.1;
        b
    };
    match t {
        Tok::Digit(d) if d > 9 => Block::text(["A", "B", "C", "D", "E", "F"][d as usize - 10], Face::Bold, size),
        Tok::Digit(d) => sans(["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][d as usize]),
        Tok::Dot => sans("."),
        Tok::Add => spaced("+"),
        Tok::Sub => spaced("−"),
        Tok::Mul => spaced("×"),
        Tok::Div => spaced("÷"),
        Tok::Neg => {
            // İşaret eksisi: işleçten ayırt edilsin diye kısa ve yukarıda
            let mut b = Block::default();
            b.put(Block::text("−", Face::Bold, size * 0.62), 0.0, -size * 0.12);
            b.w += size * 0.04;
            b
        }
        Tok::LParen => sans("("),
        Tok::RParen => sans(")"),
        Tok::Comma => sans(", "),
        Tok::Colon => spaced(":"),
        Tok::Eq => spaced("="),
        Tok::Var(v @ (Var::X | Var::Y)) => math(v.name()),
        Tok::Var(v) => sans(v.name()),
        Tok::Pi => math("π"),
        Tok::E => math("e"),
        Tok::I => math("i"),
        Tok::Ans => sans("Ans"),
        Tok::Ran => sans("Ran#"),
        Tok::Fun(f) => {
            let (n, inv) = fun_name(f);
            let mut b = sans(n);
            if inv {
                b.append(sup("−1", size));
            }
            b.append(sans("("));
            b
        }
        Tok::Sq => sup("2", size),
        Tok::Cube => sup("3", size),
        Tok::Inv => sup("−1", size),
        Tok::Fact => sans("!"),
        Tok::Pct => sans("%"),
        Tok::Dms | Tok::UDeg => sans("°"),
        Tok::URad => sup("r", size),
        Tok::UGra => sup("g", size),
        Tok::Npr => small("P"),
        Tok::Ncr => small("C"),
        Tok::Ang => sans("∠"),
        Tok::Eng(e) => small(ENG_SYMS.iter().find(|x| x.0 == e).map_or("?", |x| x.1)),
        Tok::Conv(i) => {
            let c = &CONVS[i as usize];
            small(&format!(" {}▸{}", c.from, c.to))
        }
        Tok::Const(i) => math(CONSTS[i as usize].sym),
        Tok::And => sans(" and "),
        Tok::Or => sans(" or "),
        Tok::Xor => sans(" xor "),
        Tok::Xnor => sans(" xnor "),
        Tok::Base(b) => small(match b {
            10 => "d",
            16 => "h",
            2 => "b",
            _ => "o",
        }),
        Tok::ToPolar => small(" ▸r∠θ"),
        Tok::ToRect => small(" ▸a+bi"),
    }
}

/// İmlecin bu satırdaki kalan yolu
type Cur<'a> = Option<(&'a [(usize, usize)], usize)>;

/// `icon`: tuş üstü simgesi (dx, parantez gibi ekler çizilmez)
pub fn row(r: &Row, size: f64, cur: Cur, icon: bool) -> Block {
    let mut b = Block { asc: size * 0.76, desc: size * 0.2, ..Default::default() };
    let here = match cur {
        Some(([], p)) => Some(p),
        _ => None,
    };
    let mut caret = None;
    if r.is_empty() {
        let (w, h) = (size * 0.46, size * 0.66);
        if here.is_some() {
            caret = Some((size * 0.08, size * 0.76, size * 0.14));
        }
        b.ops.push(Op::Slot(size * 0.08, -h, w, h));
        b.w = w + size * 0.16;
    }
    // Üs, solundaki terimin yüksekliğine göre konumlanır
    let mut prev_asc = size * 0.76;
    for (i, n) in r.iter().enumerate() {
        if here == Some(i) {
            caret = Some((b.w, size * 0.8, size * 0.18));
        }
        let sub = |slot: usize| match cur {
            Some(([(j, s), rest @ ..], p)) if *j == i && *s == slot => Some((rest, p)),
            _ => None,
        };
        let block = match n {
            Node::T(t) => tok(*t, size),
            Node::Txt(s) => Block::text(s, Face::Sans, size),
            Node::Over(s) => {
                let mut t = Block::text(s, Face::Sans, size);
                let y = -size * 0.82;
                t.ops.push(Op::Line(0.5, y, t.w - 0.5, y, (size * 0.06).max(1.0)));
                t.asc = size * 0.9;
                t
            }
            Node::B(Tpl::Pow | Tpl::Sci, s) => {
                let mut o = Block::default();
                let mut base = prev_asc;
                if matches!(n, Node::B(Tpl::Sci, _)) {
                    o.append(Block::text("×10", Face::Sans, size * 0.86));
                    base = size * 0.7;
                } else if i == 0 && !icon {
                    let mut e = row(&vec![], size, None, icon);
                    e.w += 1.0;
                    o.append(e);
                }
                let e = row(&s[0], (size * 0.68).max(9.0), sub(0), icon);
                let dy = -(base - size * 0.3).max(size * 0.3) - e.desc * 0.4;
                let x = o.w + size * 0.03;
                o.put(e, x, dy);
                o
            }
            Node::B(t, s) => {
                let subs: Vec<Cur> = (0..s.len()).map(sub).collect();
                template(*t, s, size, &subs, icon)
            }
        };
        prev_asc = if matches!(n, Node::T(Tok::RParen)) { prev_asc.max(size * 0.76) } else { block.asc.max(size * 0.5) };
        b.append(block);
    }
    if here.is_some_and(|p| p >= r.len()) && !r.is_empty() {
        caret = Some((b.w, size * 0.8, size * 0.18));
    }
    if let Some((x, up, down)) = caret {
        b.ops.push(Op::Caret(x, -up, down));
        b.caret = Some(x);
        b.w = b.w.max(x + 1.5);
    }
    b
}

fn frac(n: Block, d: Block, size: f64) -> Block {
    let w = n.w.max(d.w) + size * 0.24;
    let axis = -size * 0.28;
    let gap = size * 0.1;
    let mut b = Block::default();
    let th = (size * 0.06).max(1.0);
    b.ops.push(Op::Line(size * 0.06, axis, size * 0.06 + w, axis, th));
    let (nx, dx) = ((w - n.w) / 2.0, (w - d.w) / 2.0);
    let (ny, dy) = (axis - gap - n.desc, axis + gap + d.asc);
    b.put(n, size * 0.06 + nx, ny);
    b.put(d, size * 0.06 + dx, dy);
    b.w = w + size * 0.12;
    b
}

fn radical(inner: Block, index: Option<Block>, size: f64) -> Block {
    let th = (size * 0.06).max(1.0);
    let top = -(inner.asc + size * 0.12);
    let bottom = inner.desc.max(size * 0.12);
    let mut b = Block::default();
    let mut x = size * 0.05;
    let h = bottom - top;
    if let Some(i) = index {
        let y = bottom - h * 0.5 - i.desc;
        let w = i.w;
        b.put(i, x, y);
        x = (x + w - size * 0.2).max(x);
    }
    let y1 = bottom - h * 0.42;
    b.ops.push(Op::Line(x, y1 + size * 0.05, x + size * 0.12, y1, th));
    b.ops.push(Op::Line(x + size * 0.12, y1, x + size * 0.28, bottom, th * 1.5));
    b.ops.push(Op::Line(x + size * 0.28, bottom, x + size * 0.46, top, th));
    let x2 = x + size * 0.46;
    let w = inner.w + size * 0.12;
    b.ops.push(Op::Line(x2, top, x2 + w, top, th));
    b.put(inner, x2 + size * 0.06, 0.0);
    b.asc = b.asc.max(-top + th);
    b.desc = b.desc.max(bottom);
    b.w = x2 + w + size * 0.08;
    b
}

fn template(t: Tpl, s: &[Row], size: f64, cur: &[Cur], icon: bool) -> Block {
    let sm = (size * 0.82).max(10.0);
    let xs = (size * 0.6).max(if icon { 6.0 } else { 9.0 });
    let sub = |i: usize, z: f64| row(&s[i], z, cur[i], icon);
    let sans = |x: &str| Block::text(x, Face::Sans, size);
    let math = |x: &str| Block::text(x, Face::Math, size * 1.1);
    let mut b = Block::default();
    match t {
        Tpl::Frac => return frac(sub(0, sm), sub(1, sm), size),
        Tpl::Mixed => {
            b.append(sub(0, size));
            b.append(frac(sub(1, sm), sub(2, sm), size));
        }
        Tpl::Sqrt => return radical(sub(0, size), None, size),
        Tpl::Cbrt => return radical(sub(0, size), Some(Block::text("3", Face::Sans, xs)), size),
        Tpl::Root => return radical(sub(1, size), Some(sub(0, xs)), size),
        Tpl::Exp10 | Tpl::ExpE => {
            b.append(if t == Tpl::Exp10 { sans("10") } else { math("e") });
            let e = sub(0, (size * 0.68).max(9.0));
            let dy = -size * 0.42 - e.desc * 0.4;
            let x = b.w + size * 0.03;
            b.put(e, x, dy);
        }
        Tpl::LogB => {
            b.append(sans("log"));
            let k = sub(0, xs);
            let (x, dy) = (b.w, size * 0.12 + k.asc * 0.4);
            b.put(k, x, dy);
            b.append(if icon { sub(1, size) } else { sub(1, size).wrapped(size) });
        }
        Tpl::Abs => {
            let i = sub(0, size);
            let (a, d) = (i.asc + size * 0.06, i.desc + size * 0.04);
            let th = (size * 0.06).max(1.0);
            let x = i.w + size * 0.32;
            b.put(i, size * 0.2, 0.0);
            b.ops.push(Op::Line(size * 0.12, -a, size * 0.12, d, th));
            b.ops.push(Op::Line(x - size * 0.04, -a, x - size * 0.04, d, th));
            b.w = x + size * 0.1;
        }
        Tpl::Int => {
            let f = sub(0, size);
            let (lo, hi) = (sub(1, xs), sub(2, xs));
            let sg = size * 1.7;
            let sign = Block::text("∫", Face::Serif, sg);
            let sw = sign.w;
            b.put(Block { asc: 0.0, desc: 0.0, ..sign }, 0.0, size * 0.28);
            let lo_y = size * 0.42 + lo.asc * 0.5;
            let hi_y = -size * 0.86 - hi.desc * 0.2;
            let w = (lo.w - size * 0.12).max(hi.w);
            b.put(lo, sw - size * 0.12, lo_y);
            b.put(hi, sw, hi_y);
            b.w = sw + w + size * 0.08;
            b.asc = b.asc.max(size * 1.1);
            b.desc = b.desc.max(size * 0.6);
            b.append(f);
            if !icon {
                b.append(Block::space(size * 0.12));
                b.append(sans("d"));
                b.append(math("x"));
                b.append(Block::space(size * 0.08));
            }
        }
        Tpl::Sum => {
            let f = sub(0, size);
            let hi = sub(2, xs);
            let mut lo = Block::default();
            if !icon {
                lo.append(Block::text("x", Face::Math, xs * 1.1));
                lo.append(Block::text("=", Face::Sans, xs));
            }
            lo.append(sub(1, xs));
            let sign = Block::text("Σ", Face::Serif, size * 1.25);
            let w = sign.w.max(lo.w).max(hi.w);
            let (sx, lx, hx) = ((w - sign.w) / 2.0, (w - lo.w) / 2.0, (w - hi.w) / 2.0);
            let (ly, hy) = (size * 0.24 + lo.asc, -size * 0.92 - hi.desc);
            b.put(sign, sx, size * 0.08);
            b.put(lo, lx, ly);
            b.put(hi, hx, hy);
            b.append(if icon { f } else { f.wrapped(size) });
        }
        Tpl::Diff => {
            let mut dx = Block::text("d", Face::Sans, sm);
            dx.append(Block::text("x", Face::Math, sm * 1.1));
            b.append(frac(Block::text("d", Face::Sans, sm), dx, size));
            if icon {
                b.append(sub(0, size));
            } else {
                b.append(sub(0, size).wrapped(size));
                let (a, d) = (b.asc, b.desc);
                let x = b.w + size * 0.08;
                b.ops.push(Op::Line(x, -a, x, d, (size * 0.06).max(1.0)));
                let mut at = Block::text("x", Face::Math, xs * 1.1);
                at.append(Block::text("=", Face::Sans, xs));
                at.append(sub(1, xs));
                b.put(at, x + size * 0.1, d);
            }
        }
        Tpl::Pow | Tpl::Sci => {}
    }
    b
}

/// `max_w` × `max_h` alanına sığana kadar küçültür.
pub fn fit(r: &Row, size: f64, min: f64, max_w: f64, max_h: f64) -> Block {
    let mut z = size;
    loop {
        let b = row(r, z, None, false);
        if (b.w <= max_w && b.asc + b.desc <= max_h) || z <= min {
            return b;
        }
        z = (z * 0.92).max(min);
    }
}
