//! Tuş dizileri → ekranda görünen sonuç.
use calc::format::plain;
use calc::machine::*;
use std::sync::Arc;

fn feed(m: &mut Machine, keys: &str) {
    for k in keys.split_whitespace() {
        m.press(Key::parse(k).unwrap_or_else(|| panic!("tuş? {k}")));
    }
}
fn shown(m: &Machine) -> String {
    match m.screen().body {
        Body::Calc { result, .. } => result.iter().map(plain).collect::<Vec<_>>().join(" ; "),
        Body::Message { title, .. } => title,
        Body::Prompt { name, value, .. } => format!("{name}? {}", plain(&value)),
        Body::List { title, .. } => format!("[{title}]"),
    }
}
fn run(keys: &str) -> String {
    let mut m = Machine::new(Arc::default());
    feed(&mut m, keys);
    shown(&m)
}
fn check(cases: &[(&str, &str)]) {
    let bad: Vec<_> = cases
        .iter()
        .filter_map(|(k, want)| {
            let got = run(k);
            (got != *want).then(|| format!("\n  {k}\n    beklenen: {want}\n    çıkan:    {got}"))
        })
        .collect();
    assert!(bad.is_empty(), "{}", bad.concat());
}

#[test]
fn arithmetic_and_precedence() {
    check(&[
        ("1 + 2 * 3 =", "7"),
        ("neg 2 sq =", "−4"),
        ("( neg 2 ) sq =", "4"),
        ("6 / 2 ( 1 + 2 ) =", "1"),       // ×'sız çarpım bölmeden önce
        ("1 / 2 S exp =", "0.1591549431"), // 1÷(2π)
        ("2 pow 3 > pow 2 > =", "64"),
        ("2 pow 3 pow 2 =", "512"),
        ("1 0 0 0 0 0 0 0 0 0 0 =", "1×10^10"),
        ("9 9 9 9 9 9 9 9 9 9 =", "9999999999"),
        (". 1 + . 2 - . 3 =", "0"),
        ("1 5 0 * 2 0 S ans =", "30"),
        ("5 S inv =", "120"),
        ("1 0 S * 3 =", "720"),
        ("1 0 S / 4 =", "210"),
        ("5 exp 3 =", "5000"),
        ("1 / 2 exp 3 =", "1/2000"),
        ("2 exp neg 3 =", "1/500"),
        ("( 1 + 2 =", "3"), // kapanmamış parantez
        ("neg 8 S inv =", "−40320"),
        ("0 pow 0 =", "Math ERROR"),
        ("1 / 0 =", "Math ERROR"),
        ("sqrt neg 1 =", "Math ERROR"),
        ("5 + =", "Syntax ERROR"),
        ("1 . 2 . 3 =", "Syntax ERROR"),
        ("9 exp 9 9 * 1 0 =", "Math ERROR"),
        ("S sqrt neg 2 7 =", "−3"),
        ("S pow 4 > 1 6 =", "2"),
        ("( neg 8 ) pow 2 frac 3 =", "4"),
    ]);
}

#[test]
fn exact_forms() {
    check(&[
        ("1 frac 3 > + 1 frac 6 =", "1/2"),
        ("1 frac 3 > + 1 frac 6 = sd", "0.5"),
        ("1 / 3 = sd", "0.(3)"),
        ("1 / 3 = sd sd", "0.3333333333"),
        ("1 / 3 = sd sd sd", "1/3"),
        ("2 / 3 S =", "0.6666666667"), // ≈
        ("7 / 3 = S sd", "2 1/3"),
        ("7 / 3 = S sd S sd", "7/3"),
        ("S frac 1 > 2 > 3 =", "5/3"),
        ("neg S frac 1 > 2 > 3 =", "−5/3"),
        ("sqrt 8 =", "2√(2)"),
        ("sqrt 2 > + sqrt 8 =", "3√(2)"),
        ("1 / sqrt 2 =", "(√(2))/2"),
        ("1 / ( 1 + sqrt 2 > ) =", "√(2)−1"),
        ("sqrt 2 > * sqrt 3 =", "√(6)"),
        ("S exp * 2 =", "2π"),
        ("S exp / 6 =", "1/6π"),
        ("sin 6 0 ) =", "(√(3))/2"),
        ("sin 1 5 ) =", "(√(6)−√(2))/4"),
        ("tan 1 5 ) =", "2−√(3)"),
        ("tan 9 0 ) =", "Math ERROR"),
        ("sin 1 exp 9 > ) =", "−0.984807753"),
        ("S sin 1 frac 2 > ) =", "30"),
        ("S menu 2 2 sin S exp ) =", "0"),
        ("S menu 2 2 S cos neg 1 ) =", "π"),
        ("S menu 2 2 S tan 1 ) =", "1/4π"),
        ("S menu 2 3 sin 1 0 0 ) =", "1"),
        ("1 2 3 4 5 6 / 7 8 9 0 1 =", "1.564694998"),
        ("ln A exp ) =", "1"),
        ("S neg 1 0 0 0 ) =", "3"),
        ("log 2 > 1 0 2 4 =", "10"),
        ("S ( neg 5 =", "5"),
    ]);
}

#[test]
fn number_formats() {
    check(&[
        ("1 / 2 0 0 = sd", "5×10^−3"),
        ("S menu 3 3 2 1 / 2 0 0 = sd", "0.005"),
        ("S menu 3 1 2 1 / 3 S =", "0.33"),
        ("S menu 3 1 3 5 =", "5.000"),
        ("S menu 3 1 0 2 . 5 S =", "3"),
        ("S menu 3 2 4 1 2 3 4 5 =", "1.235×10^4"),
        ("S menu 3 1 2 S 0 1 / 3 ) * 3 S =", "0.99"),
        ("1 2 3 4 5 = eng", "12.345×10^3"),
        ("1 2 3 4 5 = eng eng", "12345×10^0"),
        ("1 2 3 4 5 = S eng", "0.012345×10^6"),
        ("S menu 4 1 1 5 0 0 =", "1.5k"),
        ("S menu 7 2 1 . 5 S =", "1,5"),
        ("5 optn 3 6 =", "5000"),
        ("2 dms 3 0 dms =", "2°30'0\""),
        ("2 dms 2 0 dms 3 0 dms + 9 dms 3 0 dms =", "11°50'30\""),
        ("2 . 2 5 = dms", "2°15'0\""),
        ("2 . 2 5 = dms dms", "9/4"),
        ("1 0 1 4 = S dms", "2×3×13^2"),
        ("1 0 0 0 0 0 0 0 0 7 = S dms", "1000000007"),
        ("S exp optn 2 2 =", "180"),
        ("sin S exp optn 2 2 frac 6 =", "1/2"),
    ]);
}

#[test]
fn memory_and_flow() {
    check(&[
        ("3 + 4 = + 1 =", "8"),        // Ans'tan devam
        ("2 = sq =", "4"),
        ("1 = + 1 = = = =", "5"),      // "=" yineler
        ("5 sto neg ac A neg * 2 =", "10"),
        ("3 * 4 sto ) x + 1 =", "13"),
        ("5 m+ 3 S m+ ac A m+ =", "2"),
        ("5 m+ 3 S m+ S sto m+ =", "2"),
        ("2 A int 3 =", "2"),          // 2:3
        ("2 A int 3 = =", "3"),
        ("1 + 2 = ac <  del 5 =", "6"),
        ("1 + 2 = 5 = up", "3"),
        ("1 2 3 del del 4 =", "14"),
        ("1 2 del A del =", "12"),     // UNDO
        ("9 sto neg S 9 2 = A neg =", "0"),
        ("S + 1 S ) 1 ) =", "r=√(2) ; θ=45"),
        ("S - 2 S ) 6 0 ) =", "x=1 ; y=√(3)"),
        ("S + 3 S ) 4 ) + 1 =", "6"),
        ("1 0 0 optn 1", "[Hyperbolic Func]"),
        ("S 7 1 3 =", "299792458"),
        ("1 0 S 8 1 1 =", "25.4"),
        ("1 0 0 S 8 9 2 =", "212"),
        ("neg 4 0 S 8 9 1 =", "−40"),
        ("1 S 8 7 3 S =", "0.2389029576"),
    ]);
}

#[test]
fn calc_and_solve() {
    check(&[
        ("3 x + A neg calc", "A? 0"),
        ("3 x + A neg calc 5 = 1 0 =", "35"),
        ("3 x + A neg calc 5 = 1 0 = = 6 = 1 0 =", "36"),
        ("x sq - 2 A calc 0 S calc 1 =", "x=1.414213562 ; L−R=0"),
        ("x sq A calc 2 S calc 1 =", "x=1.414213562 ; L−R=0"),
        ("x sq A calc 2 S calc neg 1 =", "x=−1.414213562 ; L−R=0"),
        ("x sq A calc 2 x - 1 S calc 5 =", "x=1 ; L−R=0"), // çift kök
        ("x sq + 1 S calc 1 =", "Can't Solve"),
        ("x sq S calc 3 =", "x=0 ; L−R=0"),
        ("sin x ) A calc . 5 S calc 1 0 =", "x=30 ; L−R=0"),
        ("S ln x > A calc 5 S calc 1 =", "x=1.609437912 ; L−R=0"),
        ("ln x ) A calc 2 S calc 1 =", "x=7.389056099 ; L−R=0"),
        ("sqrt x > A calc 3 S calc 0 =", "x=9 ; L−R=0"),
        ("1 frac x > A calc 4 S calc 1 =", "x=0.25 ; L−R=0"),
        ("x pow 3 > - 6 x sq + 1 1 x - 6 S calc 1 0 =", "x=3 ; L−R=0"),
        ("A neg x + 2 A calc 8 S calc 3 = 0 =", "x=2 ; L−R=0"),
        ("5 S calc", "Variable ERROR"),
    ]);
}

#[test]
fn calculus() {
    check(&[
        ("int x sq > 1 > 5 =", "124/3"),
        ("S menu 2 2 int sin x ) > 0 > S exp =", "2"),
        ("int sqrt 1 - x sq > > neg 1 > 1 =", "1/2π"),
        ("int 1 frac x > > 1 > A exp =", "1"),
        ("int 1 frac x > > 0 > 1 =", "Math ERROR"),
        ("S int x pow 3 > > 2 =", "12"),
        ("S int S ( x > > 0 =", "Math ERROR"),
        ("S int ln x ) > 5 =", "1/5"),
        ("S x x > 1 > 1 0 0 =", "5050"),
        ("S x 1 frac x > > 1 > 4 =", "25/12"),
        ("S x x > 5 > 1 =", "Argument ERROR"),
        ("S x x sq > 1 > 1 0 0 0 0 =", "3.33383335×10^11"),
    ]);
}

#[test]
fn complex_mode() {
    let c = |k: &str| run(&format!("menu 2 {k}"));
    assert_eq!(c("( 1 + 2 eng ) * ( 3 - eng ) ="), "5+5i");
    assert_eq!(c("eng sq ="), "−1");
    assert_eq!(c("1 / ( 1 + eng ) ="), "1/2−1/2i");
    assert_eq!(c("S ( 3 + 4 eng ="), "5");
    assert_eq!(c("optn 1 1 + eng ) ="), "45");
    assert_eq!(c("optn 2 2 + 3 eng ) ="), "2−3i");
    assert_eq!(c("2 S eng 6 0 ="), "1+√(3)i");
    assert_eq!(c("1 + eng optn 5 ="), "√(2)∠45");
    assert_eq!(c("sqrt neg 4 ="), "2i");
    assert_eq!(c("( 1 + eng ) pow 1 0 ="), "32i");
    assert_eq!(run("eng ="), ""); // Calculate modunda i yok
}

#[test]
fn base_n() {
    let c = |k: &str| run(&format!("menu 3 {k}"));
    assert_eq!(c("pow neg sin + 1 ="), "AE"); // AD + 1
    assert_eq!(c("pow tan tan = sq"), "255");
    assert_eq!(c("log 1 0 1 0 * 1 1 ="), "1 1110");
    assert_eq!(c("1 0 = log"), "1010");
    assert_eq!(c("neg 1 ="), "−1");
    assert_eq!(c("pow optn 2 0 ) ="), "FFFFFFFF");
    assert_eq!(c("2 1 4 7 4 8 3 6 4 7 + 1 ="), "Math ERROR");
    assert_eq!(c("log 2 ="), "Syntax ERROR");
    assert_eq!(c("1 2 optn 3 1 0 ="), "8"); // 12 and 10
    assert_eq!(c("7 / 2 ="), "3");
}

#[test]
fn editing() {
    // INS: imlecin sağındaki terimi şablonun içine alır
    assert_eq!(run("9 < S del sqrt > ="), "3");
    // Kesir tuşu önceki terimi paya alır
    assert_eq!(run("( 1 + 2 ) frac 6 ="), "1/2");
    assert_eq!(run("1 + 2 frac 4 ="), "3/2");
    // Yuvanın başında DEL şablonu çözer
    assert_eq!(run("sqrt 9 < del ="), "9");
    // Yukarı/aşağı pay-payda arasında gezer
    assert_eq!(run("frac 1 down 2 up del 3 ="), "3/2");
    // Hata sonrası ◄ hatanın olduğu yere götürür
    let mut m = Machine::new(Arc::default());
    feed(&mut m, "2 + * 3 = <");
    let Body::Calc { cursor: Some(c), .. } = m.screen().body else { panic!() };
    assert_eq!(c.pos, 2);
    feed(&mut m, "del 1 ="); // 2+×3 → 21×3
    assert_eq!(shown(&m), "63");
}

#[test]
fn state_round_trip() {
    let mut m = Machine::new(Arc::default());
    feed(&mut m, "S menu 2 2 S menu 3 1 4 sqrt 2 > sto neg A exp sto dms 1 frac 3 > sto inv");
    let saved = m.save();
    let mut n = Machine::new(Arc::default());
    n.load(&saved);
    assert_eq!(saved, n.save());
    feed(&mut n, "A neg sq =");
    assert_eq!(shown(&n), "2.0000");
}

/// Rastgele tuşlara basmak hiçbir zaman çökmemeli ve imleç geçerli kalmalı.
#[test]
fn monkey() {
    let names = "S A up down < > menu on optn calc int x frac sqrt sq pow log ln neg dms inv sin cos tan \
                 sto eng ( ) sd m+ del ac * / + - . exp ans = 0 1 2 3 4 5 6 7 8 9";
    let names: Vec<_> = names.split_whitespace().collect();
    let run = |mut seed: u64| {
        let mut m = Machine::new(Arc::default());
        m.ctx.limit = std::time::Duration::from_millis(30);
        for _ in 0..12_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            m.press(Key::parse(names[(seed >> 20) as usize % names.len()]).unwrap());
            let _ = (m.screen(), m.copy_text());
        }
        let _ = m.save();
    };
    std::thread::scope(|s| {
        for t in 1..=4u64 {
            s.spawn(move || run(t * 0x9E3779B97F4A7C15));
        }
    });
}
