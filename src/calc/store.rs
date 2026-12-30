//! Ayarların ve belleğin diske yazılması (basit satır tabanlı metin).

use crate::format::{NumFmt, Setup};
use crate::num::*;
use num_rational::BigRational;

fn num_out(n: &Num) -> String {
    match n {
        Num::Ex(e) => {
            let t: Vec<_> = e.0.iter().map(|t| format!("{},{},{}", t.c, t.r, t.k)).collect();
            format!("E{}", t.join(";"))
        }
        Num::Fl(f) => format!("F{}", float_to_rat(f)),
    }
}
fn num_in(s: &str) -> Option<Num> {
    if let Some(r) = s.strip_prefix('F') {
        return Some(float_from_rat(&r.parse::<BigRational>().ok()?));
    }
    let mut v = vec![];
    for t in s.strip_prefix('E')?.split(';').filter(|t| !t.is_empty()) {
        let mut p = t.split(',');
        let c = p.next()?.parse().ok()?;
        let r = p.next()?.parse().ok().filter(|r| *r > 0)?;
        v.push(Term { c, r, k: p.next()?.parse().ok()? });
    }
    Some(Num::Ex(Exact(v)))
}
pub fn c_out(c: &C) -> String {
    format!("{} {}", num_out(&c.re), num_out(&c.im))
}
pub fn c_in(s: &str) -> Option<C> {
    let (re, im) = s.split_once(' ')?;
    Some(C { re: num_in(re)?, im: num_in(im)? })
}

pub fn setup_out(s: &Setup) -> String {
    let a = ["deg", "rad", "gra"][s.angle as usize];
    let f = match s.fmt {
        NumFmt::Fix(n) => format!("fix{n}"),
        NumFmt::Sci(n) => format!("sci{n}"),
        NumFmt::Norm(n) => format!("nrm{n}"),
    };
    let b = |x: bool| x as u8;
    format!(
        "{a} {f} {} {} {} {} {} {}",
        b(s.exact_out),
        b(s.mixed),
        b(s.eng_symbol),
        b(s.comma),
        b(s.recurring),
        b(s.polar)
    )
}
pub fn setup_in(t: &str) -> Option<Setup> {
    let p: Vec<&str> = t.split(' ').collect();
    if p.len() != 8 {
        return None;
    }
    let angle = match p[0] {
        "deg" => Angle::Deg,
        "rad" => Angle::Rad,
        "gra" => Angle::Gra,
        _ => return None,
    };
    let n: u8 = p[1].get(3..)?.parse().ok()?;
    let fmt = match &p[1][..3] {
        "fix" if n <= 9 => NumFmt::Fix(n),
        "sci" if (1..=10).contains(&n) => NumFmt::Sci(n),
        "nrm" if (1..=2).contains(&n) => NumFmt::Norm(n),
        _ => return None,
    };
    let b = |i: usize| p[i] == "1";
    Some(Setup {
        angle,
        fmt,
        exact_out: b(2),
        mixed: b(3),
        eng_symbol: b(4),
        comma: b(5),
        recurring: b(6),
        polar: b(7),
    })
}
