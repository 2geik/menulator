//! Bilimsel sabitler (CODATA 2022, NIST) ve birim dönüşümleri (NIST SP 811).

use crate::num::{Num, R};
use num_bigint::BigInt;
use num_rational::BigRational;

pub struct Const {
    pub sym: &'static str,
    val: &'static str,
}
const fn c(sym: &'static str, val: &'static str) -> Const {
    Const { sym, val }
}

pub const CONST_CATS: [(&str, usize, usize); 6] = [
    ("Universal", 0, 9),
    ("Electromagnetic", 9, 16),
    ("Atomic & Nuclear", 16, 33),
    ("Physico-Chem", 33, 42),
    ("Adopted Values", 42, 46),
    ("Other", 46, 47),
];

/// Tanım gereği kesin olanlar yeterli basamakla yazıldı.
pub const CONSTS: [Const; 47] = [
    c("h", "6.62607015e-34"),
    c("ħ", "1.0545718176461563912624280033e-34"),
    c("c₀", "299792458"),
    c("ε₀", "8.8541878188e-12"),
    c("μ₀", "1.25663706127e-6"),
    c("Z₀", "376.730313412"),
    c("G", "6.67430e-11"),
    c("lₚ", "1.616255e-35"),
    c("tₚ", "5.391247e-44"),
    c("μɴ", "5.0507837393e-27"),
    c("μʙ", "9.2740100657e-24"),
    c("e", "1.602176634e-19"),
    c("Φ₀", "2.06783384846192932308111541215e-15"),
    c("G₀", "0.0000774809172986365064668082332331"),
    c("Kᴊ", "483597848416983.632447658285055"),
    c("Rᴋ", "25812.8074593045066600455167061"),
    c("mₚ", "1.67262192595e-27"),
    c("mₙ", "1.67492750056e-27"),
    c("mₑ", "9.1093837139e-31"),
    c("mμ", "1.883531627e-28"),
    c("a₀", "5.29177210544e-11"),
    c("α", "7.2973525643e-3"),
    c("rₑ", "2.8179403205e-15"),
    c("λᴄ", "2.42631023538e-12"),
    c("γₚ", "2.6752218708e8"),
    c("λᴄₚ", "1.32140985360e-15"),
    c("λᴄₙ", "1.31959090382e-15"),
    c("R∞", "10973731.568157"),
    c("μₚ", "1.41060679545e-26"),
    c("μₑ", "-9.2847646917e-24"),
    c("μₙ", "-9.6623653e-27"),
    c("μμ", "-4.49044830e-26"),
    c("mτ", "3.16754e-27"),
    c("u", "1.66053906892e-27"),
    c("F", "96485.3321233100184"),
    c("Nᴀ", "6.02214076e23"),
    c("k", "1.380649e-23"),
    c("Vₘ", "0.0224139695450141377350111028868"),
    c("R", "8.31446261815324"),
    c("c₁", "3.74177185219275801136715555593e-16"),
    c("c₂", "0.0143877687750393380214667160154"),
    c("σ", "0.0000000567037441918442945397099673189"),
    c("g", "9.80665"),
    c("atm", "101325"),
    c("Rᴋ₋₉₀", "25812.807"),
    c("Kᴊ₋₉₀", "483597.9e9"),
    c("t", "273.15"),
];

pub fn parse_dec(s: &str) -> BigRational {
    let (m, e) = match s.split_once('e') {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (s, 0),
    };
    let (i, f) = m.split_once('.').unwrap_or((m, ""));
    let n: BigInt = format!("{i}{f}").parse().unwrap();
    crate::num::unscale(n, f.len() as i32 - e)
}

impl Const {
    pub fn value(&self) -> Num {
        Num::rat(parse_dec(self.val))
    }
}

pub struct Conv {
    pub from: &'static str,
    pub to: &'static str,
    /// 1 from = num/den to
    num: &'static str,
    den: &'static str,
}
const fn v(from: &'static str, to: &'static str, num: &'static str, den: &'static str) -> Conv {
    Conv { from, to, num, den }
}

pub const CONV_CATS: [(&str, usize, usize); 9] = [
    ("Length", 0, 12),
    ("Area", 12, 14),
    ("Volume", 14, 18),
    ("Mass", 18, 22),
    ("Velocity", 22, 24),
    ("Pressure", 24, 32),
    ("Energy", 32, 36),
    ("Power", 36, 38),
    ("Temperature", 38, 40),
];

const PC: &str = "30856775814913.672789139379578";
const MMHG: &str = "133.322387415";
const PSI: &str = "4448.2216152605";
const HP: &str = "0.74569987158227022";
/// 15 °C kalorisi (Casio ile aynı tanım)
const CAL: &str = "4.1858";

pub const CONVS: [Conv; 40] = [
    v("in", "cm", "2.54", "1"),
    v("cm", "in", "1", "2.54"),
    v("ft", "m", "0.3048", "1"),
    v("m", "ft", "1", "0.3048"),
    v("yd", "m", "0.9144", "1"),
    v("m", "yd", "1", "0.9144"),
    v("mile", "km", "1.609344", "1"),
    v("km", "mile", "1", "1.609344"),
    v("n mile", "m", "1852", "1"),
    v("m", "n mile", "1", "1852"),
    v("pc", "km", PC, "1"),
    v("km", "pc", "1", PC),
    v("acre", "m²", "4046.8564224", "1"),
    v("m²", "acre", "1", "4046.8564224"),
    v("gal(US)", "L", "3.785411784", "1"),
    v("L", "gal(US)", "1", "3.785411784"),
    v("gal(UK)", "L", "4.54609", "1"),
    v("L", "gal(UK)", "1", "4.54609"),
    v("oz", "g", "28.349523125", "1"),
    v("g", "oz", "1", "28.349523125"),
    v("lb", "kg", "0.45359237", "1"),
    v("kg", "lb", "1", "0.45359237"),
    v("km/h", "m/s", "1", "3.6"),
    v("m/s", "km/h", "3.6", "1"),
    v("atm", "Pa", "101325", "1"),
    v("Pa", "atm", "1", "101325"),
    v("mmHg", "Pa", MMHG, "1"),
    v("Pa", "mmHg", "1", MMHG),
    v("kgf/cm²", "Pa", "98066.5", "1"),
    v("Pa", "kgf/cm²", "1", "98066.5"),
    // 1 lbf/in² = 4.4482216152605 N / 6.4516 cm²
    v("lbf/in²", "kPa", PSI, "645.16"),
    v("kPa", "lbf/in²", "645.16", PSI),
    v("kgf·m", "J", "9.80665", "1"),
    v("J", "kgf·m", "1", "9.80665"),
    v("J", "cal", "1", CAL),
    v("cal", "J", CAL, "1"),
    v("hp", "kW", HP, "1"),
    v("kW", "hp", "1", HP),
    v("°F", "°C", "5", "9"),
    v("°C", "°F", "9", "5"),
];

pub fn convert(i: u8, x: &Num) -> R<Num> {
    let c = &CONVS[i as usize];
    let f = Num::rat(parse_dec(c.num) / parse_dec(c.den));
    let t32 = Num::int(32);
    match c.from {
        "°F" => x.sub(&t32)?.mul(&f),
        "°C" => x.mul(&f)?.add(&t32),
        _ => x.mul(&f),
    }
}
