//! Sözdizim ağacını hesaplar.

use crate::expr::*;
use crate::format::NumFmt;
use crate::num::*;
use crate::numeric;
use crate::parse::*;
use crate::tables;
use astro_float::BigFloat;
use num_integer::Integer;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct Ctx {
    pub angle: Angle,
    pub complex: bool,
    pub fmt: NumFmt,
    pub vars: [C; 9],
    pub ans: C,
    pub rng: u64,
    /// AC'ye basılınca uzun hesap durur.
    pub cancel: Arc<AtomicBool>,
    pub start: Instant,
    pub limit: Duration,
    ticks: u32,
    /// Hesap bu süreyi aşınca bir kez çağrılır (ekranda "hesaplanıyor")
    pub on_slow: Option<(Duration, Box<dyn Fn() + Send>)>,
    slow_sent: bool,
    /// Pol/Rec'in ikinci sonucu
    pub second: Option<Num>,
}

impl Ctx {
    pub fn new(cancel: Arc<AtomicBool>) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        Ctx {
            angle: Angle::Deg,
            complex: false,
            fmt: NumFmt::Norm(1),
            vars: std::array::from_fn(|_| C::zero()),
            ans: C::zero(),
            rng: seed | 1,
            cancel,
            start: Instant::now(),
            limit: Duration::from_secs(20),
            ticks: 0,
            on_slow: None,
            slow_sent: false,
            second: None,
        }
    }
    pub fn begin(&mut self) {
        self.start = Instant::now();
        self.second = None;
        self.slow_sent = false;
        self.cancel.store(false, Ordering::Relaxed);
    }
    pub fn tick(&mut self) -> R<()> {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks % 64 == 0 {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(ErrKind::Cancelled);
            }
            let t = self.start.elapsed();
            if let Some((after, f)) = &self.on_slow
                && t > *after
                && !self.slow_sent
            {
                self.slow_sent = true;
                f();
            }
            if t > self.limit {
                return Err(ErrKind::TimeOut);
            }
        }
        Ok(())
    }
    /// xorshift64*
    fn rand(&mut self) -> u64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545F4914F6CDD1D)
    }
    /// [0, n) aralığında yansız rastgele tamsayı
    fn rand_below(&mut self, n: u64) -> u64 {
        let lim = u64::MAX - u64::MAX % n;
        loop {
            let r = self.rand();
            if r < lim {
                return r % n;
            }
        }
    }

    pub fn run(&mut self, p: &Parsed) -> Result<C, CalcErr> {
        self.eval(&p.ast).map_err(|(kind, pos)| CalcErr { kind, at: p.pos.get(pos).cloned() })
    }

    /// x'i geçici olarak `v` yapıp `f`yi hesaplar.
    pub fn with_x(&mut self, v: Num, f: &Ast) -> R<Num> {
        self.tick()?;
        let old = std::mem::replace(&mut self.vars[Var::X as usize], v.into());
        let r = self.eval(f);
        self.vars[Var::X as usize] = old;
        let r = r.map_err(|e| e.0)?;
        r.real().cloned()
    }
    pub fn fx(&mut self, x: &BigFloat, f: &Ast) -> R<BigFloat> {
        self.with_x(Num::Fl(x.clone()), f).map(|v| v.f())
    }

    pub fn eval(&mut self, a: &Ast) -> Result<C, (ErrKind, usize)> {
        // Alt hatalar kendi konumlarını taşır; yerel hata bu düğümün konumunu alır.
        macro_rules! sub {
            ($e:expr) => {
                self.eval($e)?
            };
        }
        let r: R<C> = match &a.k {
            K::Num(q) => Num::rat(q.clone()).chk().map(C::from),
            K::Pi => Ok(Num::pi().into()),
            K::E => Ok(Num::e().into()),
            K::I => {
                if self.complex {
                    Ok(C::i())
                } else {
                    Err(ErrKind::Syntax)
                }
            }
            K::Var(v) => self.recall(&self.vars[*v as usize]),
            K::Ans => self.recall(&self.ans),
            K::Ran => Ok(Num::frac(self.rand_below(1000) as i64, 1000).into()),
            K::Const(c) => Ok(tables::CONSTS[*c as usize].value().into()),
            K::Neg(x) => Ok(sub!(x).neg()),
            K::Bin(op, x, y) => {
                let (x, y) = (sub!(x), sub!(y));
                self.bin(*op, &x, &y)
            }
            K::Post(t, x) => {
                let x = sub!(x);
                self.post(*t, &x)
            }
            K::Pow(x, y) => {
                let (x, y) = (sub!(x), sub!(y));
                x.pow(&y)
            }
            K::Sci(x, y) => {
                let (x, y) = (sub!(x), sub!(y));
                (|| {
                    if y.real()?.as_int().is_none() {
                        return Err(ErrKind::Math);
                    }
                    x.mul(&C::int(10).pow(&y)?)
                })()
            }
            K::Conv(c, x) => {
                let x = sub!(x);
                x.real().and_then(|x| tables::convert(*c, x)).map(C::from)
            }
            K::Fun(f, args) => {
                let x = sub!(&args[0]);
                let y = match args.get(1) {
                    Some(b) => Some(sub!(b)),
                    None => None,
                };
                self.fun(*f, &x, y.as_ref())
            }
            K::Tpl(t, args) => match t {
                Tpl::Int => {
                    let (lo, hi) = (sub!(&args[1]), sub!(&args[2]));
                    self.no_complex()
                        .and_then(|_| numeric::integral(self, &args[0], lo.real()?, hi.real()?))
                        .map(C::from)
                }
                Tpl::Diff => {
                    let x = sub!(&args[1]);
                    self.no_complex()
                        .and_then(|_| numeric::derivative(self, &args[0], x.real()?))
                        .map(C::from)
                }
                Tpl::Sum => {
                    let (lo, hi) = (sub!(&args[1]), sub!(&args[2]));
                    self.no_complex()
                        .and_then(|_| self.sigma(&args[0], lo.real()?, hi.real()?))
                        .map(C::from)
                }
                _ => {
                    let mut v = Vec::with_capacity(args.len());
                    for x in args {
                        v.push(sub!(x));
                    }
                    self.tpl(*t, &v)
                }
            },
        };
        r.map_err(|k| (k, a.pos))
    }

    /// Karmaşık değer yalnızca Complex modunda kullanılabilir.
    fn recall(&self, c: &C) -> R<C> {
        if self.complex || c.is_real() { Ok(c.clone()) } else { Err(ErrKind::Math) }
    }
    fn no_complex(&self) -> R<()> {
        if self.complex { Err(ErrKind::Syntax) } else { Ok(()) }
    }

    fn bin(&mut self, op: Op, x: &C, y: &C) -> R<C> {
        match op {
            Op::Add => x.add(y),
            Op::Sub => x.sub(y),
            Op::Mul => x.mul(y),
            Op::Div => x.div(y),
            Op::Npr => Ok(x.real()?.npr(y.real()?)?.into()),
            Op::Ncr => Ok(x.real()?.ncr(y.real()?)?.into()),
            Op::Ang if self.complex => C::polar(x.real()?, y.real()?, self.angle),
            Op::Ang => Err(ErrKind::Syntax),
        }
    }

    fn post(&mut self, t: Tok, x: &C) -> R<C> {
        let per_turn = |u| match u {
            Angle::Deg => Num::int(360),
            Angle::Gra => Num::int(400),
            Angle::Rad => Num::pi().mul(&Num::int(2)).unwrap(),
        };
        Ok(match t {
            Tok::Sq => x.mul(x)?,
            Tok::Cube => x.mul(x)?.mul(x)?,
            Tok::Inv => C::int(1).div(x)?,
            Tok::Fact => x.real()?.factorial()?.into(),
            Tok::Pct => x.div(&C::int(100))?,
            Tok::Eng(e) => {
                let p = C::int(10).pow(&C::int(e as i64))?;
                x.mul(&p)?
            }
            Tok::UDeg | Tok::URad | Tok::UGra => {
                let u = match t {
                    Tok::UDeg => Angle::Deg,
                    Tok::URad => Angle::Rad,
                    _ => Angle::Gra,
                };
                if u == self.angle {
                    return Ok(x.clone());
                }
                x.real()?.mul(&per_turn(self.angle))?.div(&per_turn(u))?.into()
            }
            _ => return Err(ErrKind::Syntax),
        })
    }

    fn tpl(&mut self, t: Tpl, v: &[C]) -> R<C> {
        Ok(match t {
            Tpl::Frac => v[0].div(&v[1])?,
            Tpl::Mixed => {
                // −1 2/3 = −(1 + 2/3); işaret dışarıdaki (−) ile ya da tam kısımdan gelir.
                let f = v[1].div(&v[2])?;
                if v[0].is_real() && v[0].re.is_neg() { v[0].sub(&f)? } else { v[0].add(&f)? }
            }
            Tpl::Sqrt => match v[0].real() {
                Ok(x) if x.is_neg() && self.complex => {
                    C { re: Num::zero(), im: x.neg().sqrt()? }
                }
                x => x?.sqrt()?.into(),
            },
            Tpl::Cbrt => v[0].real()?.root(&Num::int(3))?.into(),
            Tpl::Root => v[1].real()?.root(v[0].real()?)?.into(),
            Tpl::Exp10 => Num::int(10).pow(v[0].real()?)?.into(),
            Tpl::ExpE => v[0].real()?.exp()?.into(),
            Tpl::LogB => v[1].real()?.log(v[0].real()?)?.into(),
            Tpl::Abs => v[0].abs()?.into(),
            _ => return Err(ErrKind::Syntax),
        })
    }

    fn fun(&mut self, f: Fun, x: &C, y: Option<&C>) -> R<C> {
        let u = self.angle;
        match f {
            Fun::Arg | Fun::Conjg | Fun::ReP | Fun::ImP if !self.complex => {
                return Err(ErrKind::Syntax);
            }
            Fun::Arg => return Ok(x.arg(u)?.into()),
            Fun::Conjg => return Ok(x.conj()),
            Fun::ReP => return Ok(x.re.clone().into()),
            Fun::ImP => return Ok(x.im.clone().into()),
            _ => {}
        }
        let x = x.real()?;
        Ok(match f {
            Fun::Sin => x.sin(u)?,
            Fun::Cos => x.cos(u)?,
            Fun::Tan => x.tan(u)?,
            Fun::Asin => x.asin(u)?,
            Fun::Acos => x.acos(u)?,
            Fun::Atan => x.atan(u)?,
            Fun::Sinh => x.sinh()?,
            Fun::Cosh => x.cosh()?,
            Fun::Tanh => x.tanh()?,
            Fun::Asinh => x.asinh()?,
            Fun::Acosh => x.acosh()?,
            Fun::Atanh => x.atanh()?,
            Fun::Ln => x.ln()?,
            Fun::Log => match y {
                Some(y) => y.real()?.log(x)?,
                None => x.log(&Num::int(10))?,
            },
            Fun::Rnd => Num::rat(self.fmt.round(&x.decimal_rat())),
            Fun::RanInt => {
                let y = y.ok_or(ErrKind::Syntax)?.real()?;
                let (a, b) = (x.as_i64(), y.as_i64());
                let (Some(a), Some(b)) = (a, b) else { return Err(ErrKind::Argument) };
                if a >= b || a.abs() >= 10_000_000_000 || b.abs() >= 10_000_000_000 {
                    return Err(ErrKind::Argument);
                }
                Num::int(a + self.rand_below((b - a + 1) as u64) as i64)
            }
            Fun::Pol | Fun::Rec => {
                let y = y.ok_or(ErrKind::Syntax)?.real()?;
                let (p, q) = if f == Fun::Pol {
                    let z = C { re: x.clone(), im: y.clone() };
                    (z.abs()?, z.arg(u)?)
                } else {
                    let z = C::polar(x, y, u)?;
                    (z.re, z.im)
                };
                self.vars[Var::X as usize] = p.clone().into();
                self.vars[Var::Y as usize] = q.clone().into();
                self.second = Some(q);
                p
            }
            _ => return Err(ErrKind::Syntax),
        }
        .into())
    }

    fn sigma(&mut self, f: &Ast, lo: &Num, hi: &Num) -> R<Num> {
        let (Some(a), Some(b)) = (lo.as_int(), hi.as_int()) else {
            return Err(ErrKind::Argument);
        };
        let lim = pow10(10);
        if a > b || a <= -&lim || b >= lim {
            return Err(ErrKind::Argument);
        }
        let mut s = Num::zero();
        let mut i = a;
        while i <= b {
            let v = self.with_x(Num::rat(i.clone().into()), f)?;
            s = s.add(&v)?;
            i.inc();
        }
        Ok(s)
    }
}
