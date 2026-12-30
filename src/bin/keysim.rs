//! Test aracı: her satırdaki boşlukla ayrılmış tuşlara basar, sonucu yazar.
//! Örnek: `sin 3 0 ) =` → `1/2 | 0.5`

use calc::format::{Setup, plain};
use calc::machine::*;
use calc::num::*;
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut m = Machine::new(Arc::default());
        for t in line.split_whitespace() {
            match Key::parse(t) {
                Some(k) => {
                    m.press(k);
                }
                None => panic!("bilinmeyen tuş: {t}"),
            }
        }
        let out = match (m.error(), m.last_value()) {
            (Some(e), _) => format!("{e:?}"),
            (_, Some(v)) => {
                // 30 basamaklı ham değer: ekran yuvarlamasından bağımsız doğrulama için
                let raw = |n: &Num| {
                    let q = n.decimal_rat();
                    if q == num_traits::Zero::zero() {
                        return "0".to_string();
                    }
                    let e = exp10(&q);
                    format!("{}e{}", round_scaled(&q, 29 - e), e - 29)
                };
                let dec = plain(&Setup::default().decimal(&v.re));
                format!("{} | {} | {} | {}", m.copy_text().unwrap().replace('\n', " ; "), dec, raw(&v.re), raw(&v.im))
            }
            _ => format!("{:?}", m.screen().body),
        };
        println!("{out}");
    }
}
