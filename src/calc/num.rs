//! Sayı katmanı.
//!
//! Bir sayı mümkün olduğu sürece *kesin* tutulur: Σ c·√r·π^k (c rasyonel, r karesiz).
//! Böylece 0.1+0.2−0.3 tam 0, sin 60° tam √3/2 olur. Kesin tutulamayanlar 192 bitlik
//! (~57 basamak) kayan noktalı sayıya düşer; ekranda yalnızca 10 basamak gösterilir.

use astro_float::{BigFloat, Consts, RoundingMode, Sign as FSign};
use num_bigint::{BigInt, BigUint, Sign};
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cell::RefCell;
use std::cmp::Ordering;

pub const P: usize = 192;
/// Ara hesaplarda (kesin → kayan dönüşümü) kullanılan ek hassasiyet.
const PX: usize = 256;
const RM: RoundingMode = RoundingMode::ToEven;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrKind {
    Math,
    Syntax,
    Argument,
    Variable,
    CantSolve,
    TimeOut,
    Cancelled,
}
pub type R<T> = Result<T, ErrKind>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Angle {
    Deg,
    Rad,
    Gra,
}

thread_local! {
    static CC: RefCell<Consts> = RefCell::new(Consts::new().expect("sabit önbelleği"));
}
fn cc<T>(f: impl FnOnce(&mut Consts) -> T) -> T {
    CC.with(|c| f(&mut c.borrow_mut()))
}

// ---------------------------------------------------------------- BigFloat yardımcıları

pub mod fl {
    use super::*;
    pub fn int(i: i64) -> BigFloat {
        BigFloat::from_i64(i, P)
    }
    pub fn f64(v: f64) -> BigFloat {
        BigFloat::from_f64(v, P)
    }
    pub fn pi() -> BigFloat {
        cc(|c| c.pi(PX, RM))
    }
    pub fn e() -> BigFloat {
        cc(|c| c.e(PX, RM))
    }
    pub fn add(a: &BigFloat, b: &BigFloat) -> BigFloat {
        a.add(b, P, RM)
    }
    pub fn sub(a: &BigFloat, b: &BigFloat) -> BigFloat {
        a.sub(b, P, RM)
    }
    pub fn mul(a: &BigFloat, b: &BigFloat) -> BigFloat {
        a.mul(b, P, RM)
    }
    pub fn div(a: &BigFloat, b: &BigFloat) -> BigFloat {
        a.div(b, P, RM)
    }
    pub fn cmp(a: &BigFloat, b: &BigFloat) -> Ordering {
        a.cmp(b).unwrap_or(0).cmp(&0)
    }
    /// |a| < |b|. (astro-float 0.9.6'daki `BigFloat::abs_cmp` işareti yok saymıyor, kullanılmaz.)
    pub fn abs_lt(a: &BigFloat, b: &BigFloat) -> bool {
        a.abs().cmp(&b.abs()).unwrap_or(0) < 0
    }
    /// a · 2^n
    pub fn shl(a: &BigFloat, n: i32) -> BigFloat {
        let mut r = a.clone();
        if !r.is_zero()
            && let Some(e) = r.exponent()
        {
            r.set_exponent(e.saturating_add(n));
        }
        r
    }
    pub fn exp(a: &BigFloat) -> BigFloat {
        cc(|c| a.exp(P, RM, c))
    }
    pub fn ln(a: &BigFloat) -> BigFloat {
        cc(|c| a.ln(P, RM, c))
    }
    pub fn sqrt(a: &BigFloat) -> BigFloat {
        a.sqrt(P, RM)
    }
    pub fn cosh(a: &BigFloat) -> BigFloat {
        cc(|c| a.cosh(P, RM, c))
    }
    pub fn sinh(a: &BigFloat) -> BigFloat {
        cc(|c| a.sinh(P, RM, c))
    }
    /// 10^n (n küçük tamsayı)
    pub fn p10(n: i32) -> BigFloat {
        let ten = int(10);
        let r = ten.powi(n.unsigned_abs() as usize, PX, RM);
        if n < 0 { BigFloat::from_i64(1, P).div(&r, PX, RM) } else { r }
    }
    pub fn to_f64(a: &BigFloat) -> f64 {
        match a.as_raw_parts() {
            Some((m, _, s, e, _)) if !a.is_zero() => {
                let hi = *m.last().unwrap() as f64 / 2f64.powi(64);
                let v = hi * 2f64.powi(e.clamp(-1100, 1100));
                if s == FSign::Neg { -v } else { v }
            }
            _ => 0.0,
        }
    }
}

pub fn bigint_to_float(n: &BigInt, p: usize) -> BigFloat {
    if n.is_zero() {
        return BigFloat::from_i64(0, p);
    }
    let (s, mut d) = n.to_u64_digits();
    let e = (d.len() * 64) as i32;
    // En az p bit olacak şekilde alttan sıfırla doldur.
    while d.len() * 64 < p {
        d.insert(0, 0);
    }
    let sign = if s == Sign::Minus { FSign::Neg } else { FSign::Pos };
    BigFloat::from_words(&d, sign, e)
}

fn rat_to_float(q: &BigRational, p: usize) -> BigFloat {
    let n = bigint_to_float(q.numer(), p);
    if q.denom().is_one() {
        return n.add(&BigFloat::from_i64(0, p), p, RM);
    }
    n.div(&bigint_to_float(q.denom(), p), p, RM)
}

/// Diskten yüklenen kayan noktalı değer (kayıptaki bütün bitler korunur)
pub fn float_from_rat(q: &BigRational) -> Num {
    Num::Fl(rat_to_float(q, PX))
}

pub fn float_to_rat(f: &BigFloat) -> BigRational {
    if f.is_zero() {
        return BigRational::zero();
    }
    let Some((m, _, s, e, _)) = f.as_raw_parts() else { return BigRational::zero() };
    let mut mag = BigUint::zero();
    for w in m.iter().rev() {
        mag = (mag << 64u32) + BigUint::from(*w as u64);
    }
    let sh = e as i64 - (m.len() * 64) as i64;
    let mut n = BigInt::from(mag);
    if s == FSign::Neg {
        n = -n;
    }
    if sh >= 0 {
        BigRational::from_integer(n << sh as u64)
    } else {
        BigRational::new(n, BigInt::one() << (-sh) as u64)
    }
}

pub fn pow10(n: u32) -> BigInt {
    BigInt::from(10).pow(n)
}

// ---------------------------------------------------------------- Kesin sayılar

#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    pub c: BigRational,
    /// Karekök içi (karesiz tamsayı, 1 = kök yok)
    pub r: u64,
    /// π'nin kuvveti
    pub k: i8,
}

/// Terimler (k, r) sırasındadır; sıfır = boş liste.
#[derive(Clone, Debug, PartialEq)]
pub struct Exact(pub Vec<Term>);

const MAX_BITS: u64 = 1400;
const MAX_TERMS: usize = 6;

impl Exact {
    pub fn rat(c: BigRational) -> Self {
        if c.is_zero() { Exact(vec![]) } else { Exact(vec![Term { c, r: 1, k: 0 }]) }
    }
    pub fn as_rat(&self) -> Option<BigRational> {
        match &self.0[..] {
            [] => Some(BigRational::zero()),
            [t] if t.r == 1 && t.k == 0 => Some(t.c.clone()),
            _ => None,
        }
    }
    fn ok(self) -> Option<Self> {
        let fine = self.0.len() <= MAX_TERMS
            && self.0.iter().all(|t| {
                t.k.abs() <= 3 && t.r < 1 << 40 && t.c.numer().bits() + t.c.denom().bits() <= MAX_BITS
            });
        fine.then_some(self)
    }
    fn collect(mut v: Vec<Term>) -> Self {
        v.sort_by_key(|t| (t.k, t.r));
        let mut out: Vec<Term> = Vec::with_capacity(v.len());
        for t in v {
            match out.last_mut() {
                Some(l) if l.r == t.r && l.k == t.k => l.c += t.c,
                _ => out.push(t),
            }
        }
        out.retain(|t| !t.c.is_zero());
        Exact(out)
    }
    fn neg(&self) -> Self {
        Exact(self.0.iter().map(|t| Term { c: -&t.c, ..*t }).collect())
    }
    fn add(&self, o: &Self) -> Option<Self> {
        Self::collect(self.0.iter().chain(&o.0).cloned().collect()).ok()
    }
    fn mul(&self, o: &Self) -> Option<Self> {
        let mut v = Vec::with_capacity(self.0.len() * o.0.len());
        for a in &self.0 {
            for b in &o.0 {
                let g = a.r.gcd(&b.r);
                let r = (a.r / g).checked_mul(b.r / g)?;
                let c = &a.c * &b.c * BigRational::from_integer(g.into());
                v.push(Term { c, r, k: a.k + b.k });
            }
        }
        Self::collect(v).ok()
    }
    fn inv(&self) -> Option<Self> {
        match &self.0[..] {
            [t] => {
                let c = (&t.c * BigRational::from_integer(t.r.into())).recip();
                Exact(vec![Term { c, r: t.r, k: -t.k }]).ok()
            }
            [a, b] if a.k == b.k => {
                // 1/(a+b) = (a−b)/(a²−b²)
                let conj = Exact(vec![a.clone(), Term { c: -&b.c, ..*b }]);
                let den = self.mul(&conj)?;
                if den.0.len() != 1 {
                    return None;
                }
                conj.mul(&den.inv()?)
            }
            _ => None,
        }
    }
    fn to_float(&self, p: usize) -> BigFloat {
        let mut s = BigFloat::from_i64(0, p);
        for t in &self.0 {
            let mut v = rat_to_float(&t.c, p);
            if t.r != 1 {
                v = v.mul(&BigFloat::from_u64(t.r, p).sqrt(p, RM), p, RM);
            }
            for _ in 0..t.k.abs() {
                let pi = fl::pi();
                v = if t.k > 0 { v.mul(&pi, p, RM) } else { v.div(&pi, p, RM) };
            }
            s = s.add(&v, p, RM);
        }
        s
    }
}

/// √n = a·√b; b'nin karesiz olduğu garanti edilemiyorsa None.
fn extract_square(n: &BigInt) -> Option<(BigInt, u64)> {
    let mut m = n.clone();
    let mut a = BigInt::one();
    let mut b = 1u64;
    let root = m.sqrt();
    if &root * &root == m {
        return Some((root, 1));
    }
    let mut p = 2u32;
    while p < 1000 {
        let bp = BigInt::from(p);
        let mut e = 0u32;
        loop {
            let (q, r) = m.div_rem(&bp);
            if !r.is_zero() {
                break;
            }
            m = q;
            e += 1;
        }
        if e > 0 {
            a *= bp.pow(e / 2);
            if e % 2 == 1 {
                b = b.checked_mul(p as u64)?;
            }
        }
        if m.is_one() {
            return Some((a, b));
        }
        p += if p == 2 { 1 } else { 2 };
    }
    let root = m.sqrt();
    if &root * &root == m {
        return Some((a * root, b));
    }
    let m = m.to_u64().filter(|m| *m < 1_000_000)?;
    Some((a, b.checked_mul(m)?))
}

// ---------------------------------------------------------------- Num

#[derive(Clone, Debug)]
pub enum Num {
    Ex(Exact),
    Fl(BigFloat),
}
use Num::*;

impl Num {
    pub fn zero() -> Self {
        Ex(Exact(vec![]))
    }
    pub fn int(i: i64) -> Self {
        Self::rat(BigRational::from_integer(i.into()))
    }
    pub fn frac(a: i64, b: i64) -> Self {
        Self::rat(BigRational::new(a.into(), b.into()))
    }
    pub fn rat(q: BigRational) -> Self {
        Ex(Exact::rat(q))
    }
    pub fn pi() -> Self {
        Ex(Exact(vec![Term { c: BigRational::one(), r: 1, k: 1 }]))
    }
    pub fn e() -> Self {
        Fl(fl::e())
    }
    pub fn f(&self) -> BigFloat {
        self.fp(P)
    }
    fn fp(&self, p: usize) -> BigFloat {
        match self {
            Ex(e) => e.to_float(p),
            Fl(f) => f.clone(),
        }
    }
    pub fn to_f64(&self) -> f64 {
        fl::to_f64(&self.f())
    }
    pub fn as_rat(&self) -> Option<BigRational> {
        match self {
            Ex(e) => e.as_rat(),
            Fl(_) => None,
        }
    }
    pub fn as_int(&self) -> Option<BigInt> {
        self.as_rat().filter(|q| q.is_integer()).map(|q| q.to_integer())
    }
    pub fn as_i64(&self) -> Option<i64> {
        self.as_int()?.to_i64()
    }
    pub fn is_zero(&self) -> bool {
        match self {
            Ex(e) => e.0.is_empty(),
            Fl(f) => f.is_zero(),
        }
    }
    pub fn sign(&self) -> Ordering {
        if self.is_zero() {
            return Ordering::Equal;
        }
        let neg = match self {
            Ex(e) if e.0.len() == 1 => e.0[0].c.is_negative(),
            Ex(e) => e.to_float(PX).is_negative(),
            Fl(f) => f.is_negative(),
        };
        if neg { Ordering::Less } else { Ordering::Greater }
    }
    pub fn is_neg(&self) -> bool {
        self.sign() == Ordering::Less
    }
    pub fn cmp(&self, o: &Num) -> Ordering {
        self.sub(o).map(|d| d.sign()).unwrap_or(Ordering::Equal)
    }

    /// Hesap makinesinin aralığı: |x| ≥ 10^100 → Math ERROR, |x| < 10^−99 → 0.
    pub fn chk(self) -> R<Num> {
        let (lo, hi) = match &self {
            Ex(e) if e.0.is_empty() => return Ok(self),
            Ex(e) if e.0.len() == 1 => {
                let t = &e.0[0];
                let b = t.c.numer().bits() as i64 - t.c.denom().bits() as i64;
                (b - 6, b + 30)
            }
            Ex(_) => (-400, 400),
            Fl(f) => {
                if f.is_nan() || f.is_inf() {
                    return Err(ErrKind::Math);
                }
                match f.exponent() {
                    Some(e) if !f.is_zero() => (e as i64 - 2, e as i64 + 2),
                    _ => return Ok(Num::zero()),
                }
            }
        };
        if lo > -325 && hi < 330 {
            return Ok(self);
        }
        let f = self.f();
        if !fl::abs_lt(&f, &fl::p10(100)) {
            Err(ErrKind::Math)
        } else if fl::abs_lt(&f, &fl::p10(-99)) {
            Ok(Num::zero())
        } else {
            Ok(self)
        }
    }

    pub fn neg(&self) -> Num {
        match self {
            Ex(e) => Ex(e.neg()),
            Fl(f) => Fl(f.neg()),
        }
    }
    pub fn abs(&self) -> Num {
        if self.is_neg() { self.neg() } else { self.clone() }
    }
    pub fn add(&self, o: &Num) -> R<Num> {
        if self.is_zero() {
            return Ok(o.clone());
        }
        if o.is_zero() {
            return Ok(self.clone());
        }
        if let (Ex(a), Ex(b)) = (self, o)
            && let Some(r) = a.add(b)
        {
            return Ex(r).chk();
        }
        let (a, b) = (self.f(), o.f());
        let r = fl::add(&a, &b);
        // Yuvarlama artığı: neredeyse eşit iki sayının farkı sıfır sayılır.
        if fl::abs_lt(&r, &fl::shl(&a, -150)) {
            return Ok(Num::zero());
        }
        Fl(r).chk()
    }
    pub fn sub(&self, o: &Num) -> R<Num> {
        self.add(&o.neg())
    }
    pub fn mul(&self, o: &Num) -> R<Num> {
        if self.is_zero() || o.is_zero() {
            return Ok(Num::zero());
        }
        if let (Ex(a), Ex(b)) = (self, o)
            && let Some(r) = a.mul(b)
        {
            return Ex(r).chk();
        }
        Fl(fl::mul(&self.f(), &o.f())).chk()
    }
    pub fn inv(&self) -> R<Num> {
        if self.is_zero() {
            return Err(ErrKind::Math);
        }
        if let Ex(a) = self
            && let Some(r) = a.inv()
        {
            return Ex(r).chk();
        }
        Fl(fl::div(&fl::int(1), &self.f())).chk()
    }
    pub fn div(&self, o: &Num) -> R<Num> {
        if o.is_zero() {
            return Err(ErrKind::Math);
        }
        if let (Ex(a), Ex(b)) = (self, o)
            && let Some(r) = b.inv().and_then(|b| a.mul(&b))
        {
            return Ex(r).chk();
        }
        if self.is_zero() {
            return Ok(Num::zero());
        }
        Fl(fl::div(&self.f(), &o.f())).chk()
    }

    pub fn sqrt(&self) -> R<Num> {
        if self.is_neg() {
            return Err(ErrKind::Math);
        }
        if self.is_zero() {
            return Ok(Num::zero());
        }
        if let Some(q) = self.as_rat()
            && let Some((a, b)) = extract_square(&(q.numer() * q.denom()))
        {
            let c = BigRational::new(a, q.denom().clone());
            if let Some(e) = Exact(vec![Term { c, r: b, k: 0 }]).ok() {
                return Ok(Ex(e));
            }
        }
        // √(c·π²) = √c·π
        if let Ex(e) = self
            && let [t] = &e.0[..]
            && t.k == 2
            && t.r == 1
        {
            return Num::rat(t.c.clone()).sqrt()?.mul(&Num::pi());
        }
        Ok(snap(&fl::sqrt(&self.f())))
    }

    /// Tamsayı kuvveti (n büyükse kayan noktaya düşer).
    fn powi(&self, n: &BigInt) -> R<Num> {
        if n.is_negative() {
            return self.inv()?.powi(&-n);
        }
        if n.is_zero() {
            return if self.is_zero() { Err(ErrKind::Math) } else { Ok(Num::int(1)) };
        }
        if self.is_zero() {
            return Ok(Num::zero());
        }
        let small = n.to_u32().filter(|n| *n <= 100_000);
        if let (Ex(e), Some(k)) = (self, small) {
            let bits: u64 =
                e.0.iter().map(|t| t.c.numer().bits() + t.c.denom().bits()).max().unwrap_or(0);
            let unit = e.as_rat().is_some_and(|q| q.abs().is_one());
            if unit {
                return Ok(if k % 2 == 0 { Num::int(1) } else { self.clone() });
            }
            if bits.saturating_sub(2) * (k as u64) <= MAX_BITS {
                let (mut base, mut acc, mut k) = (e.clone(), Exact::rat(BigRational::one()), k);
                let r = loop {
                    if k & 1 == 1 {
                        match acc.mul(&base) {
                            Some(v) => acc = v,
                            None => break None,
                        }
                    }
                    k >>= 1;
                    if k == 0 {
                        break Some(acc);
                    }
                    match base.mul(&base) {
                        Some(v) => base = v,
                        None => break None,
                    }
                };
                if let Some(r) = r {
                    return Ex(r).chk();
                }
            }
        }
        let r = float_pow(&self.abs(), &Num::rat(BigRational::from_integer(n.clone())))?;
        Ok(if self.is_neg() && n.is_odd() { r.neg() } else { r })
    }

    pub fn pow(&self, y: &Num) -> R<Num> {
        // Yuvarlama hatasıyla tamsayıya çok yakın üsler
        let y = &match y {
            Fl(f) => snap(f),
            e => e.clone(),
        };
        if let Some(q) = y.as_rat() {
            if q.is_integer() {
                return self.powi(&q.to_integer());
            }
            if self.is_zero() {
                return if q.is_positive() { Ok(Num::zero()) } else { Err(ErrKind::Math) };
            }
            if q.denom() == &BigInt::from(2) && !self.is_neg() && self.as_rat().is_some() {
                return self.sqrt()?.powi(q.numer());
            }
            if self.is_neg() {
                // Reel kök yalnızca tek paydalı üslerde vardır: (−8)^(2/3) = 4
                if q.denom().is_even() {
                    return Err(ErrKind::Math);
                }
                let r = float_pow(&self.neg(), y)?;
                return Ok(if q.numer().is_odd() { r.neg() } else { r });
            }
            return float_pow(self, y);
        }
        match self.sign() {
            Ordering::Less => Err(ErrKind::Math),
            Ordering::Equal if y.is_neg() => Err(ErrKind::Math),
            Ordering::Equal => Ok(Num::zero()),
            Ordering::Greater => float_pow(self, y),
        }
    }
    /// ⁿ√x
    pub fn root(&self, n: &Num) -> R<Num> {
        self.pow(&n.inv()?)
    }

    pub fn exp(&self) -> R<Num> {
        let x = self.f();
        guard_exp(fl::to_f64(&x))?;
        if fl::to_f64(&x) < -300.0 {
            return Ok(Num::zero());
        }
        Ok(snap(&fl::exp(&x))).and_then(Num::chk)
    }
    pub fn ln(&self) -> R<Num> {
        if self.sign() != Ordering::Greater {
            return Err(ErrKind::Math);
        }
        if self.as_rat().is_some_and(|q| q.is_one()) {
            return Ok(Num::zero());
        }
        Ok(snap(&fl::ln(&self.f())))
    }
    pub fn log(&self, base: &Num) -> R<Num> {
        let d = base.ln()?;
        if d.is_zero() {
            return Err(ErrKind::Math);
        }
        let n = self.ln()?;
        if n.is_zero() {
            return Ok(n);
        }
        Ok(snap(&fl::div(&n.f(), &d.f())))
    }

    /// Açının derece cinsinden kesin değeri (varsa)
    fn exact_deg(&self, u: Angle) -> Option<BigRational> {
        match u {
            Angle::Deg => self.as_rat(),
            Angle::Gra => Some(self.as_rat()? * BigRational::new(9.into(), 10.into())),
            Angle::Rad => match self {
                Ex(e) => match &e.0[..] {
                    [] => Some(BigRational::zero()),
                    [t] if t.r == 1 && t.k == 1 => {
                        Some(&t.c * BigRational::from_integer(180.into()))
                    }
                    _ => None,
                },
                Fl(_) => None,
            },
        }
    }
    fn to_rad(&self, u: Angle) -> BigFloat {
        let d = match u {
            Angle::Rad => return self.f(),
            Angle::Deg => 180,
            Angle::Gra => 200,
        };
        self.fp(PX).mul(&fl::pi(), PX, RM).div(&BigFloat::from_i64(d, PX), P, RM)
    }
    pub fn sin(&self, u: Angle) -> R<Num> {
        self.trig(u, false)
    }
    pub fn cos(&self, u: Angle) -> R<Num> {
        self.trig(u, true)
    }
    fn trig(&self, u: Angle, cos: bool) -> R<Num> {
        let rad = if let Some(q) = self.exact_deg(u) {
            let full = BigRational::from_integer(360.into());
            let mut d = &q - (&q / &full).floor() * &full;
            if cos {
                d += BigRational::from_integer(90.into());
            }
            if let Some(v) = sin_table(&d) {
                return Ok(v);
            }
            // Tam çember indirgemesi rasyonel yapıldığı için büyük açılarda da kayıp yok.
            let r = rat_to_float(&d, PX).mul(&fl::pi(), PX, RM);
            let r = r.div(&BigFloat::from_i64(180, PX), PX, RM);
            return Ok(snap(&cc(|c| r.sin(P, RM, c))));
        } else {
            self.to_rad(u)
        };
        // Bu büyüklükte periyot içindeki konum 57 basamakla bile güvenilir değil.
        if !fl::abs_lt(&rad, &fl::p10(40)) {
            return Err(ErrKind::Math);
        }
        let v = cc(|c| if cos { rad.cos(P, RM, c) } else { rad.sin(P, RM, c) });
        if fl::abs_lt(&v, &fl::shl(&rad, -150)) {
            return Ok(Num::zero());
        }
        Ok(snap(&v))
    }
    pub fn tan(&self, u: Angle) -> R<Num> {
        let c = self.cos(u)?;
        self.sin(u)?.div(&c).map(|v| if let Fl(f) = &v { snap(f) } else { v })
    }

    fn from_rad(f: &BigFloat, u: Angle) -> Num {
        let d = match u {
            Angle::Rad => return snap(f),
            Angle::Deg => 180,
            Angle::Gra => 200,
        };
        snap(&f.mul(&BigFloat::from_i64(d, PX), PX, RM).div(&fl::pi(), P, RM))
    }
    pub fn asin(&self, u: Angle) -> R<Num> {
        if self.abs().cmp(&Num::int(1)) == Ordering::Greater {
            return Err(ErrKind::Math);
        }
        Ok(Self::from_rad(&{
            let x = self.unit_f();
            cc(|c| x.asin(P, RM, c))
        }, u))
    }
    pub fn acos(&self, u: Angle) -> R<Num> {
        if self.abs().cmp(&Num::int(1)) == Ordering::Greater {
            return Err(ErrKind::Math);
        }
        Ok(Self::from_rad(&{
            let x = self.unit_f();
            cc(|c| x.acos(P, RM, c))
        }, u))
    }
    /// [−1, 1] dışına yuvarlama ile taşmayı engeller.
    fn unit_f(&self) -> BigFloat {
        let one = fl::int(1);
        self.f().clamp(&one.neg(), &one)
    }
    pub fn atan(&self, u: Angle) -> R<Num> {
        Ok(Self::from_rad(&{
            let x = self.f();
            cc(|c| x.atan(P, RM, c))
        }, u))
    }
    /// (−180°, 180°] aralığında atan2
    pub fn atan2(y: &Num, x: &Num, u: Angle) -> R<Num> {
        let half = match u {
            Angle::Deg => Num::int(180),
            Angle::Gra => Num::int(200),
            Angle::Rad => Num::pi(),
        };
        match x.sign() {
            Ordering::Equal => match y.sign() {
                Ordering::Equal => Ok(Num::zero()),
                Ordering::Greater => half.div(&Num::int(2)),
                Ordering::Less => half.div(&Num::int(-2)),
            },
            Ordering::Greater => y.div(x)?.atan(u),
            Ordering::Less => {
                let a = y.div(x)?.atan(u)?;
                if y.is_neg() { a.sub(&half) } else { a.add(&half) }
            }
        }
    }

    pub fn sinh(&self) -> R<Num> {
        guard_exp(self.to_f64().abs())?;
        snap(&fl::sinh(&self.f())).chk()
    }
    pub fn cosh(&self) -> R<Num> {
        guard_exp(self.to_f64().abs())?;
        snap(&fl::cosh(&self.f())).chk()
    }
    pub fn tanh(&self) -> R<Num> {
        let v = self.to_f64();
        if v.abs() > 200.0 {
            return Ok(Num::int(if v > 0.0 { 1 } else { -1 }));
        }
        Ok(snap(&{
            let x = self.f();
            cc(|c| x.tanh(P, RM, c))
        }))
    }
    pub fn asinh(&self) -> R<Num> {
        Ok(snap(&{
            let x = self.f();
            cc(|c| x.asinh(P, RM, c))
        }))
    }
    pub fn acosh(&self) -> R<Num> {
        if self.cmp(&Num::int(1)) == Ordering::Less {
            return Err(ErrKind::Math);
        }
        let x = self.f().max(&fl::int(1));
        Ok(snap(&cc(|c| x.acosh(P, RM, c))))
    }
    pub fn atanh(&self) -> R<Num> {
        if self.abs().cmp(&Num::int(1)) != Ordering::Less {
            return Err(ErrKind::Math);
        }
        Ok(snap(&{
            let x = self.f();
            cc(|c| x.atanh(P, RM, c))
        }))
    }

    pub fn factorial(&self) -> R<Num> {
        let n = self.count()?;
        if n > 69 {
            return Err(ErrKind::Math);
        }
        let r = (1..=n).fold(BigInt::one(), |a, i| a * i);
        Ok(Num::rat(BigRational::from_integer(r)))
    }
    fn count(&self) -> R<u64> {
        let n = match self {
            Fl(f) => snap(f).as_i64(),
            _ => self.as_i64(),
        };
        n.filter(|n| (0..10_000_000_000).contains(n)).map(|n| n as u64).ok_or(ErrKind::Math)
    }
    pub fn npr(&self, r: &Num) -> R<Num> {
        let (n, r) = (self.count()?, r.count()?);
        if r > n {
            return Err(ErrKind::Math);
        }
        let lim = pow10(100);
        let mut a = BigInt::one();
        for i in 0..r {
            a *= n - i;
            if a >= lim {
                return Err(ErrKind::Math);
            }
        }
        Ok(Num::rat(BigRational::from_integer(a)))
    }
    pub fn ncr(&self, r: &Num) -> R<Num> {
        let (n, r) = (self.count()?, r.count()?);
        if r > n {
            return Err(ErrKind::Math);
        }
        let r = r.min(n - r);
        let lim = pow10(100);
        let mut a = BigInt::one();
        for i in 0..r {
            a = a * (n - i) / (i + 1);
            if a >= lim {
                return Err(ErrKind::Math);
            }
        }
        Ok(Num::rat(BigRational::from_integer(a)))
    }

    /// Ondalık gösterim için rasyonel karşılık. Kayan noktalı sayılar önce 40 basamağa
    /// yuvarlanır; böylece 2.4999…9 (57 dokuz) 2.5 gibi davranır.
    pub fn decimal_rat(&self) -> BigRational {
        if let Some(q) = self.as_rat() {
            return q;
        }
        round_sig(&float_to_rat(&self.fp(PX)), 40)
    }
}

fn guard_exp(x: f64) -> R<()> {
    if x > 240.0 { Err(ErrKind::Math) } else { Ok(()) }
}

fn float_pow(x: &Num, y: &Num) -> R<Num> {
    // x > 0
    if x.as_rat().is_some_and(|q| q.is_one()) {
        return Ok(Num::int(1));
    }
    let fx = x.fp(PX);
    let l = cc(|c| fx.ln(PX, RM, c)).mul(&y.fp(PX), PX, RM);
    let approx = fl::to_f64(&l);
    guard_exp(approx)?;
    if approx < -300.0 {
        return Ok(Num::zero());
    }
    snap(&cc(|c| l.exp(P, RM, c))).chk()
}

/// sin d°, d 15'in katıysa kesin değer
fn sin_table(d: &BigRational) -> Option<Num> {
    if !d.is_integer() {
        return None;
    }
    let mut d = d.to_integer().mod_floor(&360.into()).to_i64()?;
    if d % 15 != 0 {
        return None;
    }
    let neg = d >= 180;
    d %= 180;
    if d > 90 {
        d = 180 - d;
    }
    let t = |n: i64, dn: i64, r: u64| Term { c: BigRational::new(n.into(), dn.into()), r, k: 0 };
    let e = match d {
        0 => Exact(vec![]),
        15 => Exact(vec![t(-1, 4, 2), t(1, 4, 6)]),
        30 => Exact(vec![t(1, 2, 1)]),
        45 => Exact(vec![t(1, 2, 2)]),
        60 => Exact(vec![t(1, 2, 3)]),
        75 => Exact(vec![t(1, 4, 2), t(1, 4, 6)]),
        _ => Exact(vec![t(1, 1, 1)]),
    };
    Some(Ex(if neg { e.neg() } else { e }))
}

// ---------------------------------------------------------------- Kesin değeri tanıma

/// `q`'ya 2^−bits bağıl hatayla uyan, payı·paydası `lim`i geçmeyen kesir
fn cf_match(q: &BigRational, bits: u32, lim: &BigInt) -> Option<BigRational> {
    if q.is_zero() {
        return Some(BigRational::zero());
    }
    let tol = q.abs() / BigRational::from_integer(BigInt::one() << bits);
    let (mut h0, mut h1) = (BigInt::zero(), BigInt::one());
    let (mut k0, mut k1) = (BigInt::one(), BigInt::zero());
    let (mut n, mut d) = (q.numer().clone(), q.denom().clone());
    loop {
        let (a, r) = n.div_mod_floor(&d);
        let h2 = &a * &h1 + &h0;
        let k2 = &a * &k1 + &k0;
        if h2.abs() * &k2 > *lim {
            return None;
        }
        let c = BigRational::new(h2.clone(), k2.clone());
        if !c.is_zero() && (&c - q).abs() <= tol {
            return Some(c);
        }
        if r.is_zero() {
            return None;
        }
        (h0, h1, k0, k1) = (h1, h2, k1, k2);
        (n, d) = (d, r);
    }
}

thread_local! {
    /// İntegral/türev/SOLVE içinde kesin değer aramak gereksiz yavaşlatır.
    static FAST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub fn set_fast(on: bool) -> bool {
    FAST.with(|f| f.replace(on))
}

/// Sonuç aslında bir kesir ya da π'nin kesir katıysa (2^−150 ≈ 10^−45 hatayla) kesin hâline çevirir.
pub fn snap(f: &BigFloat) -> Num {
    if FAST.with(|x| x.get()) {
        return Fl(f.clone());
    }
    snap_tol(f, 150)
}
pub fn snap_tol(f: &BigFloat, bits: u32) -> Num {
    if f.is_nan() || f.is_inf() {
        return Fl(f.clone());
    }
    if f.is_zero() {
        return Num::zero();
    }
    // Olasılıkla tesadüfi eşleşmeyi dışlamak için sınır, toleransla birlikte daralır.
    let lim = pow10(if bits >= 120 { 20 } else { 9 });
    if let Some(q) = cf_match(&float_to_rat(f), bits, &lim) {
        return Num::rat(q);
    }
    let over_pi = float_to_rat(&f.div(&fl::pi(), PX, RM));
    if let Some(q) = cf_match(&over_pi, bits, &pow10(9)) {
        return Ex(Exact(vec![Term { c: q, r: 1, k: 1 }]));
    }
    Fl(f.clone())
}

// ---------------------------------------------------------------- Ondalık yuvarlama

/// floor(log10 |q|), q ≠ 0
pub fn exp10(q: &BigRational) -> i32 {
    let q = q.abs();
    let bits = q.numer().bits() as f64 - q.denom().bits() as f64;
    let mut e = (bits * std::f64::consts::LOG10_2).floor() as i32;
    let ge = |e: i32| {
        if e >= 0 {
            q.numer() >= &(q.denom() * pow10(e as u32))
        } else {
            &(q.numer() * pow10(-e as u32)) >= q.denom()
        }
    };
    while !ge(e) {
        e -= 1;
    }
    while ge(e + 1) {
        e += 1;
    }
    e
}

/// q·10^n, yarım yukarı (sıfırdan uzağa) yuvarlanmış
pub fn round_scaled(q: &BigRational, n: i32) -> BigInt {
    let s = if n >= 0 {
        q * BigRational::from_integer(pow10(n as u32))
    } else {
        q / BigRational::from_integer(pow10(-n as u32))
    };
    s.round().to_integer()
}
pub fn unscale(m: BigInt, n: i32) -> BigRational {
    if n >= 0 {
        BigRational::new(m, pow10(n as u32))
    } else {
        BigRational::from_integer(m * pow10(-n as u32))
    }
}
/// `d` anlamlı basamağa yuvarla
pub fn round_sig(q: &BigRational, d: i32) -> BigRational {
    if q.is_zero() {
        return q.clone();
    }
    let n = d - 1 - exp10(q);
    unscale(round_scaled(q, n), n)
}

// ---------------------------------------------------------------- Karmaşık sayılar

#[derive(Clone, Debug)]
pub struct C {
    pub re: Num,
    pub im: Num,
}

impl From<Num> for C {
    fn from(re: Num) -> Self {
        C { re, im: Num::zero() }
    }
}

impl C {
    pub fn zero() -> Self {
        Num::zero().into()
    }
    pub fn int(i: i64) -> Self {
        Num::int(i).into()
    }
    pub fn i() -> Self {
        C { re: Num::zero(), im: Num::int(1) }
    }
    pub fn is_real(&self) -> bool {
        self.im.is_zero()
    }
    pub fn real(&self) -> R<&Num> {
        if self.is_real() { Ok(&self.re) } else { Err(ErrKind::Math) }
    }
    pub fn is_zero(&self) -> bool {
        self.re.is_zero() && self.im.is_zero()
    }
    pub fn neg(&self) -> C {
        C { re: self.re.neg(), im: self.im.neg() }
    }
    pub fn conj(&self) -> C {
        C { re: self.re.clone(), im: self.im.neg() }
    }
    pub fn add(&self, o: &C) -> R<C> {
        Ok(C { re: self.re.add(&o.re)?, im: self.im.add(&o.im)? })
    }
    pub fn sub(&self, o: &C) -> R<C> {
        self.add(&o.neg())
    }
    pub fn mul(&self, o: &C) -> R<C> {
        if self.is_real() && o.is_real() {
            return Ok(self.re.mul(&o.re)?.into());
        }
        Ok(C {
            re: self.re.mul(&o.re)?.sub(&self.im.mul(&o.im)?)?,
            im: self.re.mul(&o.im)?.add(&self.im.mul(&o.re)?)?,
        })
    }
    pub fn div(&self, o: &C) -> R<C> {
        if o.is_real() {
            return Ok(C { re: self.re.div(&o.re)?, im: self.im.div(&o.re)? });
        }
        let n = self.mul(&o.conj())?;
        let d = o.norm2()?;
        Ok(C { re: n.re.div(&d)?, im: n.im.div(&d)? })
    }
    fn norm2(&self) -> R<Num> {
        self.re.mul(&self.re)?.add(&self.im.mul(&self.im)?)
    }
    pub fn abs(&self) -> R<Num> {
        if self.is_real() { Ok(self.re.abs()) } else { self.norm2()?.sqrt() }
    }
    pub fn arg(&self, u: Angle) -> R<Num> {
        Num::atan2(&self.im, &self.re, u)
    }
    pub fn polar(r: &Num, t: &Num, u: Angle) -> R<C> {
        Ok(C { re: r.mul(&t.cos(u)?)?, im: r.mul(&t.sin(u)?)? })
    }
    pub fn pow(&self, y: &C) -> R<C> {
        let y = y.real()?;
        if self.is_real() {
            return Ok(self.re.pow(y)?.into());
        }
        let n = y.as_i64().filter(|n| n.abs() <= 1000).ok_or(ErrKind::Math)?;
        let mut acc = C::int(1);
        for _ in 0..n.abs() {
            acc = acc.mul(self)?;
        }
        if n < 0 { C::int(1).div(&acc) } else { Ok(acc) }
    }
}
