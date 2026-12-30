//! Sonuçların gösterimi. Her biçim, ekranda çizilecek bir `Row` üretir.

use crate::expr::{Node, Row, Tpl};
use crate::num::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumFmt {
    /// Ondalık basamak sayısı (0–9)
    Fix(u8),
    /// Anlamlı basamak sayısı (1–10)
    Sci(u8),
    /// 1: |x| < 10^−2 üstel; 2: |x| < 10^−9 üstel
    Norm(u8),
}

impl NumFmt {
    /// Ondalık kısımda kalacak basamak sayısı (`round_scaled` için)
    fn places(self, q: &BigRational) -> i32 {
        let e = exp10(q);
        match self {
            NumFmt::Fix(n) if e < 10 => (n as i32).min(9 - e.max(0)),
            NumFmt::Sci(n) => n as i32 - 1 - e,
            _ => 9 - e,
        }
    }
    /// Rnd( : değeri görünen basamaklara yuvarlar.
    pub fn round(self, q: &BigRational) -> BigRational {
        if q.is_zero() {
            return q.clone();
        }
        let n = self.places(q);
        unscale(round_scaled(q, n), n)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub angle: Angle,
    pub fmt: NumFmt,
    /// MathO (kesin sonuç) / DecimalO
    pub exact_out: bool,
    pub mixed: bool,
    pub eng_symbol: bool,
    pub comma: bool,
    pub recurring: bool,
    pub polar: bool,
}
impl Default for Setup {
    fn default() -> Self {
        Setup {
            angle: Angle::Deg,
            fmt: NumFmt::Norm(1),
            exact_out: true,
            mixed: false,
            eng_symbol: false,
            comma: false,
            recurring: true,
            polar: false,
        }
    }
}

fn txt(s: impl Into<String>) -> Node {
    Node::Txt(s.into())
}

/// m·10^−n → sabit noktalı yazı. `trim`: sondaki sıfırları at.
fn fixed(m: &BigInt, n: i32, trim: bool) -> String {
    let mut s = m.abs().to_string();
    if n <= 0 {
        s.extend(std::iter::repeat_n('0', -n as usize));
        return s;
    }
    let n = n as usize;
    if s.len() <= n {
        s = "0".repeat(n + 1 - s.len()) + &s;
    }
    s.insert(s.len() - n, '.');
    if trim {
        s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
    }
    s
}

/// (yazı, 10'un üssü)
fn decimal(q: &BigRational, fmt: NumFmt) -> (String, Option<i32>) {
    if q.is_zero() {
        return match fmt {
            NumFmt::Fix(n) => (fixed(&BigInt::zero(), n as i32, false), None),
            NumFmt::Sci(n) => (fixed(&BigInt::zero(), n as i32 - 1, false), Some(0)),
            _ => ("0".into(), None),
        };
    }
    let sign = if q.is_negative() { "−" } else { "" };
    let r = fmt.round(q);
    let trim = matches!(fmt, NumFmt::Norm(_));
    if r.is_zero() {
        return (fixed(&BigInt::zero(), fmt.places(q), false), None);
    }
    let e = exp10(&r);
    let sci = match fmt {
        NumFmt::Fix(_) => e >= 10,
        NumFmt::Sci(_) => true,
        NumFmt::Norm(1) => !(-2..10).contains(&e),
        NumFmt::Norm(_) => !(-9..10).contains(&e),
    };
    if sci {
        let d = if let NumFmt::Sci(n) = fmt { n as i32 } else { 10 };
        let m = round_scaled(&r, d - 1 - e);
        let trim = !matches!(fmt, NumFmt::Sci(_));
        return (format!("{sign}{}", fixed(&m, d - 1, trim)), Some(e));
    }
    let n = match fmt {
        NumFmt::Fix(_) => fmt.places(&r),
        _ => 9 - e,
    };
    (format!("{sign}{}", fixed(&round_scaled(&r, n), n, trim)), None)
}

fn with_exp(s: String, e: Option<i32>) -> Row {
    match e {
        None => vec![txt(s)],
        Some(e) => vec![
            txt(s + "×10"),
            Node::B(Tpl::Pow, vec![vec![txt(e.to_string().replace('-', "−"))]]),
        ],
    }
}

fn digits(n: &BigInt) -> usize {
    n.abs().to_string().len()
}

fn frac(n: &BigInt, d: &BigInt) -> Node {
    Node::B(Tpl::Frac, vec![vec![txt(n.to_string())], vec![txt(d.to_string())]])
}

pub const ENG_SYMS: [(i8, &str); 11] = [
    (-15, "f"),
    (-12, "p"),
    (-9, "n"),
    (-6, "μ"),
    (-3, "m"),
    (3, "k"),
    (6, "M"),
    (9, "G"),
    (12, "T"),
    (15, "P"),
    (18, "E"),
];

impl Setup {
    fn mark(&self, mut r: Row) -> Row {
        if self.comma {
            for n in &mut r {
                if let Node::Txt(s) | Node::Over(s) = n {
                    *s = s.replace('.', ",");
                }
            }
        }
        r
    }

    pub fn decimal(&self, x: &Num) -> Row {
        let q = x.decimal_rat();
        if self.eng_symbol && !q.is_zero() {
            let e = exp10(&self.fmt.round(&q)).div_euclid(3) * 3;
            if let Some((_, s)) = ENG_SYMS.iter().find(|(k, _)| *k as i32 == e) {
                let (m, _) = decimal(&(unscale(BigInt::one(), e) * &q), self.eng_fmt());
                return self.mark(vec![txt(m + s)]);
            }
        }
        let (s, e) = decimal(&q, self.fmt);
        self.mark(with_exp(s, e))
    }
    /// Mühendislik gösteriminde mantis 1–999 arası düz yazılır.
    fn eng_fmt(&self) -> NumFmt {
        match self.fmt {
            NumFmt::Fix(n) => NumFmt::Fix(n),
            _ => NumFmt::Norm(2),
        }
    }
    /// ENG tuşu: m × 10^e (e üçün katı)
    pub fn eng(&self, x: &Num, e: i32) -> Option<Row> {
        let q = x.decimal_rat();
        let m = if q.is_zero() { q } else { round_sig(&q, 10) * unscale(BigInt::one(), e) };
        // Mantis ekrana sığmıyorsa kaydırma yapılmaz
        if !m.is_zero() && !(-9..10).contains(&exp10(&m)) {
            return None;
        }
        let (s, inner) = decimal(&m, self.eng_fmt());
        if inner.is_some() {
            return None;
        }
        Some(self.mark(with_exp(s, Some(e))))
    }
    /// ENG'in ilk basışındaki üs
    pub fn eng_start(x: &Num) -> i32 {
        let q = x.decimal_rat();
        if q.is_zero() { 0 } else { exp10(&round_sig(&q, 10)).div_euclid(3) * 3 }
    }

    /// Kesir / kök / π biçimi; ondalıktan farklı bir gösterim yoksa None.
    pub fn exact(&self, x: &Num, mixed: bool) -> Option<Row> {
        let Num::Ex(e) = x else { return None };
        if let Some(q) = e.as_rat() {
            if q.is_integer() {
                return None;
            }
            return self.fraction(&q, mixed);
        }
        if let [t] = &e.0[..]
            && t.k == 1
            && t.r == 1
        {
            return pi_form(&t.c);
        }
        if e.0.iter().any(|t| t.k != 0) || e.0.len() > 2 {
            return None;
        }
        surd_form(&e.0)
    }
    fn fraction(&self, q: &BigRational, mixed: bool) -> Option<Row> {
        let (n, d) = (q.numer().abs(), q.denom());
        let mut r = vec![];
        if q.is_negative() {
            r.push(txt("−"));
        }
        if mixed && n > *d {
            let (w, m) = n.div_rem(d);
            if digits(&w) + digits(&m) + digits(d) + 2 > 10 {
                return None;
            }
            r.push(txt(w.to_string()));
            r.push(frac(&m, d));
        } else {
            if digits(&n) + digits(d) + 1 > 10 {
                return None;
            }
            r.push(frac(&n, d));
        }
        Some(r)
    }

    /// 1/7 → 0.(142857)
    pub fn recurring(&self, x: &Num) -> Option<Row> {
        if !self.recurring {
            return None;
        }
        let q = x.as_rat()?;
        if q.is_integer() || digits(q.numer()) + digits(q.denom()) > 12 {
            return None;
        }
        let (int, mut rem): (BigInt, BigInt) = q.numer().abs().div_rem(q.denom());
        let mut d = q.denom().clone();
        let mut pre = 0;
        for p in [2, 5] {
            let p = BigInt::from(p);
            let mut c = 0;
            while (&d % &p).is_zero() {
                d /= &p;
                c += 1;
            }
            pre = pre.max(c);
        }
        if d.is_one() {
            return None;
        }
        let mut period = 1;
        let mut m = BigInt::from(10) % &d;
        while !m.is_one() {
            m = m * 10 % &d;
            period += 1;
            if period > 20 {
                return None;
            }
        }
        if digits(&int) + pre + period > 22 {
            return None;
        }
        let mut s = String::new();
        for _ in 0..pre + period {
            let (g, r): (BigInt, BigInt) = (rem * 10i32).div_rem(q.denom());
            s += &g.to_string();
            rem = r;
        }
        let sign = if q.is_negative() { "−" } else { "" };
        Some(self.mark(vec![txt(format!("{sign}{int}.{}", &s[..pre])), Node::Over(s[pre..].into())]))
    }

    /// Derece-dakika-saniye
    pub fn dms(&self, x: &Num) -> Option<Row> {
        let q = x.decimal_rat();
        let cs = round_scaled(&(&q * BigRational::from_integer(3600.into())), 2);
        if cs.abs() >= BigInt::from(360_000i64 * 10_000_000) {
            return None;
        }
        let sign = if cs.is_negative() { "−" } else { "" };
        let (d, r) = cs.abs().div_rem(&360_000.into());
        let (m, s) = r.div_rem(&6000.into());
        Some(self.mark(vec![txt(format!("{sign}{d}°{m}'{}\"", fixed(&s, 2, true)))]))
    }

    /// S⇔D ile dolaşılan biçimler; ilki "=" sonrası, `approx` ise "≈" sonrası gösterilen.
    pub fn forms(&self, x: &C, approx: bool) -> Vec<Row> {
        let mut v = vec![];
        if x.is_real() {
            v.extend(self.exact(&x.re, self.mixed));
            if !v.is_empty() {
                v.extend(self.recurring(&x.re));
            }
            v.push(self.decimal(&x.re));
        } else {
            v.extend(self.complex(x, true));
            v.extend(self.complex(x, false));
            v.dedup();
        }
        if approx || !self.exact_out {
            v.rotate_right(1);
        }
        v
    }

    fn part(&self, x: &Num, exact: bool) -> Option<Row> {
        if !exact {
            return Some(self.decimal(x));
        }
        self.exact(x, false).or_else(|| x.as_int().map(|_| self.decimal(x)))
    }
    fn complex(&self, z: &C, exact: bool) -> Option<Row> {
        if self.polar {
            let mut r = self.part(&z.abs().ok()?, exact)?;
            r.push(txt("∠"));
            r.extend(self.part(&z.arg(self.angle).ok()?, exact)?);
            return Some(r);
        }
        let mut r = if z.re.is_zero() { vec![] } else { self.part(&z.re, exact)? };
        let neg = z.im.is_neg();
        if neg {
            r.push(txt("−"));
        } else if !r.is_empty() {
            r.push(txt("+"));
        }
        let im = z.im.abs();
        if im.as_i64() != Some(1) {
            let multi = matches!(&im, Num::Ex(e) if e.0.len() > 1) && exact;
            let p = self.part(&im, exact)?;
            if multi && !matches!(p[..], [Node::B(Tpl::Frac, _)]) {
                r.push(txt("("));
                r.extend(p);
                r.push(txt(")"));
            } else {
                r.extend(p);
            }
        }
        r.push(txt("i"));
        Some(r)
    }
}

fn pi_form(c: &BigRational) -> Option<Row> {
    let (n, d) = (c.numer().abs(), c.denom());
    if digits(&n) + digits(d) > 8 {
        return None;
    }
    let mut r = vec![];
    if c.is_negative() {
        r.push(txt("−"));
    }
    if !d.is_one() {
        r.push(frac(&n, d));
    } else if !n.is_one() {
        r.push(txt(n.to_string()));
    }
    r.push(txt("π"));
    Some(r)
}

/// (±a√b ± d√e) / c;  a, c, d < 100 ve kök içi < 1000 iken
fn surd_form(ts: &[Term]) -> Option<Row> {
    let den = ts.iter().fold(BigInt::one(), |a, t| a.lcm(t.c.denom()));
    if den >= 100.into() {
        return None;
    }
    let mut parts: Vec<(i64, u64)> = vec![];
    for t in ts {
        let n = (&t.c * BigRational::from_integer(den.clone())).to_integer().to_i64()?;
        if n.abs() >= if t.r == 1 { 1000 } else { 100 } || t.r >= 1000 {
            return None;
        }
        parts.push((n, t.r));
    }
    // Artı terim önce yazılır: √6−√2, 2−√3
    if parts.len() == 2 && parts[0].0 < 0 && parts[1].0 > 0 {
        parts.swap(0, 1);
    }
    let all_neg = parts.iter().all(|p| p.0 < 0) && !den.is_one() && parts.len() == 1;
    let mut r = vec![];
    let mut out = vec![];
    if all_neg {
        out.push(txt("−"));
        parts[0].0 = -parts[0].0;
    }
    for (i, (n, rad)) in parts.iter().enumerate() {
        let mut s = String::new();
        if *n < 0 {
            s.push('−');
        } else if i > 0 {
            s.push('+');
        }
        if *rad == 1 || n.abs() != 1 {
            s += &n.abs().to_string();
        }
        if !s.is_empty() {
            r.push(txt(s));
        }
        if *rad != 1 {
            r.push(Node::B(Tpl::Sqrt, vec![vec![txt(rad.to_string())]]));
        }
    }
    if den.is_one() {
        out.extend(r);
    } else {
        out.push(Node::B(Tpl::Frac, vec![r, vec![txt(den.to_string())]]));
    }
    Some(out)
}

/// FACT: 10 basamağa kadar pozitif tamsayının asal çarpanları
pub fn factorize(x: &Num) -> Option<Row> {
    let mut n = x.as_i64().filter(|n| (1..10_000_000_000).contains(n))?;
    if n == 1 {
        return Some(vec![txt("1")]);
    }
    let mut r = vec![];
    let mut push = |p: i64, e: u32| {
        let sep = if r.is_empty() { "" } else { "×" };
        r.push(txt(format!("{sep}{p}")));
        if e > 1 {
            r.push(Node::B(Tpl::Pow, vec![vec![txt(e.to_string())]]));
        }
    };
    let mut p = 2;
    while p * p <= n {
        let mut e = 0;
        while n % p == 0 {
            n /= p;
            e += 1;
        }
        if e > 0 {
            push(p, e);
        }
        p += 1;
    }
    if n > 1 {
        push(n, 1);
    }
    Some(r)
}

/// Pano ve testler için düz metin
pub fn plain(r: &Row) -> String {
    let mut s = String::new();
    for n in r {
        match n {
            Node::Txt(t) => s += t,
            Node::Over(t) => s += &format!("({t})"),
            Node::B(Tpl::Frac, a) => {
                let p = |r: &Row| {
                    let t = plain(r);
                    if t.chars().all(|c| c.is_ascii_digit()) { t } else { format!("({t})") }
                };
                if s.chars().last().is_some_and(|c| c.is_ascii_digit()) {
                    s.push(' ');
                }
                s += &format!("{}/{}", p(&a[0]), p(&a[1]));
            }
            Node::B(Tpl::Sqrt, a) => s += &format!("√({})", plain(&a[0])),
            Node::B(_, a) => s += &format!("^{}", plain(&a[0])),
            Node::T(_) => {}
        }
    }
    s
}
