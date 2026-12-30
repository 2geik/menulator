//! Sayısal integral, türev ve SOLVE.

use crate::eval::Ctx;
use crate::num::*;
use crate::parse::Ast;
use astro_float::BigFloat;
use std::cell::RefCell;
use std::cmp::Ordering;

/// Kapsam boyunca kesin değer aramayı kapatır.
struct Fast(bool);
impl Fast {
    fn on() -> Self {
        Fast(set_fast(true))
    }
}
impl Drop for Fast {
    fn drop(&mut self) {
        set_fast(self.0);
    }
}

// ---------------------------------------------------------------- İntegral
//
// Uyarlamalı bölme: düzgün parçalarda Gauss-Legendre (24/40 nokta), uç noktalarında
// tekillik olabilecek parçalarda tanh-sinh.

/// (q, w): düğümün uca bağıl uzaklığı ve ağırlığı; yarım genişlik 1 iken x = ±(1−q).
type Nodes = Vec<(BigFloat, BigFloat)>;
thread_local! {
    static NODES: RefCell<Vec<std::rc::Rc<Nodes>>> = const { RefCell::new(vec![]) };
}
const MAX_LEVEL: usize = 6;

/// Seviye k'nın yeni düğümleri (h = 2^−k). Seviye 0'ın ilk elemanı orta noktadır (t = 0).
fn nodes(level: usize) -> std::rc::Rc<Nodes> {
    NODES.with(|c| {
        let mut c = c.borrow_mut();
        while c.len() <= level {
            let k = c.len();
            let step = if k == 0 { 1 } else { 2 };
            let mut j = if k == 0 { 0 } else { 1 };
            let mut v = vec![];
            let one = fl::int(1);
            let half_pi = fl::shl(&fl::pi(), -1);
            loop {
                let t = fl::shl(&fl::int(j), -(k as i32));
                if fl::to_f64(&t) > 4.5 {
                    break;
                }
                // a = π/2·sinh t;  q = 1 − tanh a = 2/(1+e^{2a});  w = π/2·cosh t / cosh² a
                let a = fl::mul(&half_pi, &fl::sinh(&t));
                let q = fl::div(&fl::int(2), &fl::add(&one, &fl::exp(&fl::shl(&a, 1))));
                let ch = fl::cosh(&a);
                let w = fl::div(&fl::mul(&half_pi, &fl::cosh(&t)), &fl::mul(&ch, &ch));
                v.push((q, w));
                j += step;
            }
            c.push(std::rc::Rc::new(v));
        }
        c[level].clone()
    })
}

/// n noktalı Gauss-Legendre düğümleri (yalnız x > 0; n çift) ve ağırlıkları
fn gauss(n: usize) -> Nodes {
    let one = fl::int(1);
    (0..n / 2)
        .map(|i| {
            let guess = (std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut x = fl::f64(guess);
            let mut dp = one.clone();
            for _ in 0..6 {
                let (mut p0, mut p1) = (one.clone(), x.clone());
                for k in 2..=n as i64 {
                    let t = fl::mul(&fl::int(2 * k - 1), &fl::mul(&x, &p1));
                    let p2 = fl::div(&fl::sub(&t, &fl::mul(&fl::int(k - 1), &p0)), &fl::int(k));
                    (p0, p1) = (p1, p2);
                }
                // P'ₙ = n(x·Pₙ − Pₙ₋₁)/(x²−1)
                let num = fl::mul(&fl::int(n as i64), &fl::sub(&fl::mul(&x, &p1), &p0));
                dp = fl::div(&num, &fl::sub(&fl::mul(&x, &x), &one));
                x = fl::sub(&x, &fl::div(&p1, &dp));
            }
            let s = fl::mul(&fl::sub(&one, &fl::mul(&x, &x)), &fl::mul(&dp, &dp));
            (x, fl::div(&fl::int(2), &s))
        })
        .collect()
}
thread_local! {
    static GAUSS: std::rc::Rc<[Nodes; 2]> = std::rc::Rc::new([gauss(24), gauss(40)]);
}

/// Hedef bağıl hata (log10)
const GOAL: f64 = -20.0;

/// d/size'ın log10'u
fn rel(d: &BigFloat, size: &BigFloat) -> f64 {
    if size.is_zero() {
        return -99.0;
    }
    let v = fl::to_f64(&fl::div(d, size)).abs();
    if v > 0.0 { v.log10().max(-99.0) } else { -99.0 }
}
fn err_of(est: f64, size: &BigFloat) -> BigFloat {
    if est <= -99.0 {
        return fl::int(0);
    }
    fl::mul(size, &fl::p10(est.min(90.0).ceil() as i32))
}

fn gauss_panel(c: &mut Ctx, f: &Ast, a: &BigFloat, b: &BigFloat, scale: &BigFloat) -> R<(Panel, f64)> {
    let r = fl::shl(&fl::sub(b, a), -1);
    let mid = fl::shl(&fl::add(a, b), -1);
    let rules = GAUSS.with(|g| g.clone());
    let mut res = [fl::int(0), fl::int(0)];
    let mut abs = fl::int(0);
    for (rule, out) in rules.iter().zip(&mut res) {
        abs = fl::int(0);
        for (x, w) in rule {
            let d = fl::mul(&r, x);
            for p in [fl::add(&mid, &d), fl::sub(&mid, &d)] {
                let v = fl::mul(&sample(c, f, &p, &d)?, w);
                *out = fl::add(out, &v);
                abs = fl::add(&abs, &v.abs());
            }
        }
        *out = fl::mul(out, &r);
    }
    let abs = fl::mul(&abs, &r);
    let size = abs.max(scale);
    let d = fl::sub(&res[0], &res[1]);
    // Analitik fonksiyonda hata ρ^(−2n): 40 nokta, 24 noktanın hatasının ~1.67. kuvveti.
    // Düzgünlük parçanın kendi büyüklüğüne göre ölçülür (küçük parçadaki köşe gizlenmesin).
    let own = rel(&d, &abs);
    let est = rel(&d, &size) + if own < -8.0 { 0.5 * own } else { 0.0 };
    let [_, val] = res;
    let err = err_of(est, &size);
    Ok((Panel { a: a.clone(), b: b.clone(), val, err, abs, depth: 0, edge: false }, est))
}

struct Panel {
    a: BigFloat,
    b: BigFloat,
    val: BigFloat,
    err: BigFloat,
    /// ∫|f|
    abs: BigFloat,
    depth: u32,
    /// İntegralin alt ya da üst sınırına değiyor mu?
    edge: bool,
}

/// Tek noktadaki tanımsızlığı (sin x / x, x = 0 gibi) komşu noktayla aşar.
fn sample(c: &mut Ctx, f: &Ast, x: &BigFloat, width: &BigFloat) -> R<BigFloat> {
    match c.fx(x, f) {
        Err(ErrKind::Math) => {
            let eps = fl::shl(width, -100);
            c.fx(&fl::add(x, &eps), f)
        }
        r => r,
    }
}

fn panel(
    c: &mut Ctx,
    f: &Ast,
    (a, b): (BigFloat, BigFloat),
    (depth, edge): (u32, bool),
    scale: &BigFloat,
) -> R<Panel> {
    let (g, est) = gauss_panel(c, f, &a, &b, scale)?;
    let g = Panel { depth, edge, ..g };
    if est < GOAL || !edge {
        return Ok(g);
    }
    let t = tanh_sinh(c, f, a, b, scale)?;
    Ok(if fl::abs_lt(&t.err, &g.err) { Panel { depth, edge, ..t } } else { g })
}

fn tanh_sinh(c: &mut Ctx, f: &Ast, a: BigFloat, b: BigFloat, scale: &BigFloat) -> R<Panel> {
    let r = fl::shl(&fl::sub(&b, &a), -1);
    let mid = fl::shl(&fl::add(&a, &b), -1);
    let (mut sum, mut asum) = (fl::int(0), fl::int(0));
    let mut prev = fl::int(0);
    let mut tail = fl::int(0);
    let mut out = None;
    let mut last_diff = 0.0;
    for k in 0..=MAX_LEVEL {
        let ns = nodes(k);
        let last = ns.len() - 1;
        for (j, (q, w)) in ns.iter().enumerate() {
            if k == 0 && j == 0 {
                let v = fl::mul(&sample(c, f, &mid, &r)?, w);
                sum = fl::add(&sum, &v);
                asum = fl::add(&asum, &v.abs());
                continue;
            }
            let d = fl::mul(&r, q);
            for (x, end) in [(fl::add(&a, &d), &a), (fl::sub(&b, &d), &b)] {
                if fl::cmp(&x, end) == Ordering::Equal {
                    continue;
                }
                let v = fl::mul(&sample(c, f, &x, &d)?, w);
                if j == last {
                    tail = tail.max(&v.abs());
                }
                sum = fl::add(&sum, &v);
                asum = fl::add(&asum, &v.abs());
            }
        }
        let h = |s: &BigFloat| fl::shl(&fl::mul(s, &r), -(k as i32));
        let (val, abs) = (h(&sum), h(&asum));
        let size = abs.max(scale);
        // Ardışık iki seviye farkının büyüklüğü (log10, bağıl)
        let step = fl::sub(&val, &prev);
        let diff = rel(&step, &abs);
        let end = rel(&h(&tail), &size);
        // Düzgün fonksiyonda doğru basamak sayısı her seviyede ikiye katlanır; o durumda
        // gerçek hata, son farktan çok daha küçüktür (temkinli olarak 1.5 katı alınır).
        let fast = k >= 3 && last_diff < -2.0 && diff < 1.5 * last_diff;
        let est = (rel(&step, &size) + if fast { 0.5 * diff } else { 0.0 }).max(end);
        let err = err_of(est, &size);
        prev = val.clone();
        out = Some(Panel { a: a.clone(), b: b.clone(), val, err, abs, depth: 0, edge: true });
        // Yakınsadı ya da (köşe, sıçrama, hızlı salınım) bölmek daha verimli
        let slow = (k >= 3 && diff > -1.0) || (k >= 4 && !fast);
        if (k >= 3 && est < GOAL - 2.0) || slow {
            break;
        }
        last_diff = diff;
    }
    Ok(out.unwrap())
}

pub fn integral(c: &mut Ctx, f: &Ast, lo: &Num, hi: &Num) -> R<Num> {
    let _fast = Fast::on();
    let (a, b, flip) = match lo.cmp(hi) {
        Ordering::Equal => return Ok(Num::zero()),
        Ordering::Less => (lo.f(), hi.f(), false),
        Ordering::Greater => (hi.f(), lo.f(), true),
    };
    let zero = fl::int(0);
    let w = fl::sub(&b, &a);
    // Simetri merkezine denk gelmeyen üç başlangıç parçası
    let cut = |t: f64| fl::add(&a, &fl::mul(&w, &fl::f64(t)));
    let pts = [a.clone(), cut(0.3125), cut(0.671875), b.clone()];
    let mut ps = vec![];
    for i in 0..3 {
        ps.push(panel(c, f, (pts[i].clone(), pts[i + 1].clone()), (0, i != 1), &zero)?);
    }
    loop {
        let sum = |g: fn(&Panel) -> &BigFloat| ps.iter().fold(fl::int(0), |s, p| fl::add(&s, g(p)));
        let (val, err, abs) = (sum(|p| &p.val), sum(|p| &p.err), sum(|p| &p.abs));
        let bound = |d: i32| fl::mul(&abs, &fl::p10(-d));
        let good = !fl::abs_lt(&bound(18), &err);
        // En hatalı parçayı ikiye böl
        let worst = ps
            .iter()
            .enumerate()
            .max_by(|x, y| fl::cmp(&x.1.err, &y.1.err))
            .map(|(i, _)| i)
            .unwrap();
        if good || ps[worst].depth > 70 || ps.len() > 20_000 {
            if !good && fl::abs_lt(&bound(12), &err) {
                return Err(ErrKind::Math);
            }
            let val = if flip { val.neg() } else { val };
            if !fl::abs_lt(&bound(17), &val) {
                return Ok(Num::zero()); // +/− alanlar birbirini götürüyor
            }
            let r = if good { snap_tol(&val, 56) } else { Num::Fl(val) };
            return r.chk();
        }
        let p = ps.swap_remove(worst);
        let m = fl::shl(&fl::add(&p.a, &p.b), -1);
        let edge = |x: &BigFloat, y: &BigFloat| {
            p.edge && (fl::cmp(x, &a) == Ordering::Equal || fl::cmp(y, &b) == Ordering::Equal)
        };
        let (e1, e2, d) = (edge(&p.a, &m), edge(&m, &p.b), p.depth + 1);
        ps.push(panel(c, f, (p.a.clone(), m.clone()), (d, e1), &abs)?);
        ps.push(panel(c, f, (m, p.b.clone()), (d, e2), &abs)?);
    }
}

// ---------------------------------------------------------------- Türev

pub fn derivative(c: &mut Ctx, f: &Ast, x0: &Num) -> R<Num> {
    let _fast = Fast::on();
    let x = x0.f();
    let one = fl::int(1);
    let size = if x.is_zero() || !fl::abs_lt(&x, &one) {
        x.abs().max(&one)
    } else {
        x.abs()
    };
    let h = fl::mul(&size, &fl::p10(-12));
    let h2 = fl::shl(&h, -1);
    let f0 = c.fx(&x, f)?;
    let p1 = c.fx(&fl::add(&x, &h2), f)?;
    let m1 = c.fx(&fl::sub(&x, &h2), f)?;
    let p2 = c.fx(&fl::add(&x, &h), f)?;
    let m2 = c.fx(&fl::sub(&x, &h), f)?;
    // Sağ ve sol eğim farkı h ile küçülmüyorsa nokta türevlenebilir değil (|x|, x = 0).
    let kink = |p: &BigFloat, m: &BigFloat, h: &BigFloat| {
        let two_f0 = fl::shl(&f0, 1);
        fl::div(&fl::sub(&fl::add(p, m), &two_f0), h).abs()
    };
    let (k2, k1) = (kink(&p2, &m2, &h), kink(&p1, &m1, &h2));
    let scale = fl::div(&f0.abs().max(&p2.abs()), &size);
    let slope = fl::div(&fl::sub(&p2, &m2), &fl::shl(&h, 1));
    let noise = fl::mul(&fl::add(&scale, &slope.abs()), &fl::p10(-25));
    if fl::abs_lt(&noise, &k1) && fl::abs_lt(&fl::mul(&k2, &fl::f64(0.7)), &k1) {
        return Err(ErrKind::Math);
    }
    // Beş noktalı fark: (−f(+2h)+8f(+h)−8f(−h)+f(−2h))/12h, burada h → h2
    let d = fl::sub(&fl::mul(&fl::int(8), &fl::sub(&p1, &m1)), &fl::sub(&p2, &m2));
    let d = fl::div(&d, &fl::mul(&fl::int(12), &h2));
    if fl::abs_lt(&d, &fl::mul(&scale, &fl::p10(-30))) {
        return Ok(Num::zero());
    }
    snap_tol(&d, 100).chk()
}

// ---------------------------------------------------------------- SOLVE

/// g(x) = sol − sağ
struct Eqn<'a> {
    l: &'a Ast,
    r: Option<&'a Ast>,
}
impl Eqn<'_> {
    fn parts(&self, c: &mut Ctx, x: Num) -> R<(Num, Num)> {
        let l = c.with_x(x.clone(), self.l)?;
        let r = match self.r {
            Some(r) => c.with_x(x, r)?,
            None => Num::zero(),
        };
        Ok((l, r))
    }
    fn g(&self, c: &mut Ctx, x: &BigFloat) -> R<BigFloat> {
        let (l, r) = self.parts(c, Num::Fl(x.clone()))?;
        Ok(l.sub(&r)?.f())
    }
    /// |g(x)| sol/sağ büyüklüğüne göre sıfır sayılacak kadar küçük mü?
    fn is_root(&self, c: &mut Ctx, x: &Num, digits: i32) -> R<bool> {
        let (l, r) = self.parts(c, x.clone())?;
        let d = l.sub(&r)?.f();
        let s = l.f().abs().max(&r.f().abs()).max(&fl::p10(-20));
        Ok(d.is_zero() || fl::abs_lt(&d, &fl::mul(&s, &fl::p10(-digits))))
    }
}

/// Dönüş: (kök, sol−sağ)
pub fn solve(c: &mut Ctx, l: &Ast, r: Option<&Ast>, guess: &Num) -> R<(Num, Num)> {
    let _fast = Fast::on();
    let q = Eqn { l, r };
    let x0 = guess.f();
    let root = match newton(c, &q, &x0)? {
        Some(x) => x,
        None => scan(c, &q, &x0)?.ok_or(ErrKind::CantSolve)?,
    };
    let (a, b) = q.parts(c, root.clone())?;
    let mut diff = a.sub(&b)?;
    let s = a.f().abs().max(&b.f().abs()).max(&fl::int(1));
    if fl::abs_lt(&diff.f(), &fl::mul(&s, &fl::p10(-25))) {
        diff = Num::zero();
    }
    Ok((root, diff))
}

/// x yakınında, denklemi tam sağlayan sade bir kesir varsa onu döndürür.
fn tidy(c: &mut Ctx, q: &Eqn, x: &BigFloat) -> R<Option<Num>> {
    let mut cand = vec![];
    if fl::abs_lt(x, &fl::p10(-9)) {
        cand.push(Num::zero());
    }
    for bits in [30, 60] {
        if let n @ Num::Ex(_) = snap_tol(x, bits) {
            cand.push(n);
        }
    }
    for n in cand {
        match q.is_root(c, &n, 45) {
            Ok(true) => return Ok(Some(n)),
            Ok(false) | Err(ErrKind::Math) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

fn newton(c: &mut Ctx, q: &Eqn, x0: &BigFloat) -> R<Option<Num>> {
    let mut x = x0.clone();
    let mut last_step: Option<BigFloat> = None;
    let one = fl::int(1);
    for it in 0..250 {
        let gx = match q.g(c, &x) {
            Ok(v) => v,
            Err(ErrKind::Math) => {
                // Tanım kümesinin dışına çıkıldı: son adımı yarıla
                let Some(s) = last_step.take().filter(|_| it < 240) else { return Ok(None) };
                let h = fl::shl(&s, -1);
                x = fl::sub(&x, &h);
                last_step = Some(h);
                continue;
            }
            Err(e) => return Err(e),
        };
        if gx.is_zero() {
            return Ok(Some(tidy(c, q, &x)?.unwrap_or(Num::Fl(x))));
        }
        let size = x.abs().max(&fl::p10(-3));
        let h = fl::mul(&size, &fl::p10(-20));
        let (gp, gm) = match (q.g(c, &fl::add(&x, &h)), q.g(c, &fl::sub(&x, &h))) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) if e != ErrKind::Math => return Err(e),
            _ => return Ok(None),
        };
        let d = fl::div(&fl::sub(&gp, &gm), &fl::shl(&h, 1));
        if d.is_zero() {
            return Ok(None);
        }
        let mut step = fl::div(&gx, &d).neg();
        // Düz bölgede uçup gitmesin
        let max = fl::mul(&x.abs().max(&one), &fl::int(100));
        if fl::abs_lt(&max, &step) {
            step = if step.is_negative() { max.neg() } else { max };
        }
        x = fl::add(&x, &step);
        if fl::abs_lt(&step, &fl::mul(&x.abs().max(&one), &fl::p10(-8))) {
            if let Some(n) = tidy(c, q, &x)? {
                return Ok(Some(n));
            }
            if fl::abs_lt(&step, &fl::mul(&x.abs().max(&fl::p10(-60)), &fl::p10(-26))) {
                let n = Num::Fl(x);
                return Ok(q.is_root(c, &n, 20)?.then_some(n));
            }
        }
        last_step = Some(step);
    }
    Ok(None)
}

/// Tahminden iki yana genişleyerek işaret değişimi arar, bulunca ikiye böler.
fn scan(c: &mut Ctx, q: &Eqn, x0: &BigFloat) -> R<Option<Num>> {
    let mut starts = vec![x0.clone()];
    for i in 0..160 {
        // 0.1, 0.2, … sonra geometrik büyüme (~10^6'ya kadar)
        let d = if i < 100 { 0.1 * (i + 1) as f64 } else { 10.0 * 1.22f64.powi(i - 99) };
        starts.push(fl::add(x0, &fl::f64(d)));
        starts.push(fl::sub(x0, &fl::f64(d)));
    }
    let val = |c: &mut Ctx, x: &BigFloat| match q.g(c, x) {
        Ok(v) => Ok(Some(v)),
        Err(ErrKind::Math) => Ok(None),
        Err(e) => Err(e),
    };
    // [sağ, sol] taraftaki son nokta
    let first = val(c, x0)?;
    let mut last = [(x0.clone(), first.clone()), (x0.clone(), first)];
    for (n, x) in starts.iter().enumerate().skip(1) {
        let side = (n + 1) % 2;
        let v = val(c, x)?;
        if let (Some(a), Some(b)) = (&last[side].1, &v)
            && a.is_negative() != b.is_negative()
            && let Some(r) = bisect(c, q, last[side].0.clone(), x.clone(), a.is_negative())?
        {
            return Ok(Some(r));
        }
        last[side] = (x.clone(), v);
    }
    // İşaret değişmeyen (teğet) kökler için birkaç farklı başlangıçtan Newton
    for x in starts.iter().skip(1).step_by(9) {
        if let Some(r) = newton(c, q, x)? {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

fn bisect(c: &mut Ctx, q: &Eqn, mut a: BigFloat, mut b: BigFloat, neg_a: bool) -> R<Option<Num>> {
    for _ in 0..170 {
        let m = fl::shl(&fl::add(&a, &b), -1);
        let v = match q.g(c, &m) {
            Ok(v) => v,
            Err(ErrKind::Math) => return Ok(None),
            Err(e) => return Err(e),
        };
        if v.is_zero() {
            a = m;
            break;
        }
        if v.is_negative() == neg_a { a = m } else { b = m }
    }
    if let Some(n) = tidy(c, q, &a)? {
        return Ok(Some(n));
    }
    let n = Num::Fl(a);
    // Kutup (tan gibi) işaret değiştirir ama kök değildir.
    Ok(q.is_root(c, &n, 20)?.then_some(n))
}
