//! Renkler ve yazı tipleri; açık/koyu görünüme göre.

use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_foundation::*;

#[derive(Clone, Copy)]
pub struct Rgb(pub u32);

impl Rgb {
    pub fn ns(self) -> Retained<NSColor> {
        self.alpha(1.0)
    }
    pub fn alpha(self, a: f64) -> Retained<NSColor> {
        let c = |s: u32| ((self.0 >> s) & 255) as f64 / 255.0;
        NSColor::colorWithSRGBRed_green_blue_alpha(c(16), c(8), c(0), a)
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub lcd: Rgb,
    pub lcd_edge: Rgb,
    pub ink: Rgb,
    pub ink_dim: Rgb,
    pub fkey: Rgb,
    pub fkey_ink: Rgb,
    pub nkey: Rgb,
    pub nkey_ink: Rgb,
    pub blue_key: Rgb,
    pub edge: Rgb,
    pub label: Rgb,
    pub shift: Rgb,
    pub alpha: Rgb,
    pub base: Rgb,
    pub complex: Rgb,
}

const LIGHT: Theme = Theme {
    lcd: Rgb(0xDCE4D2),
    lcd_edge: Rgb(0xB4BEA8),
    ink: Rgb(0x1B2016),
    ink_dim: Rgb(0x66705B),
    fkey: Rgb(0x35383D),
    fkey_ink: Rgb(0xFFFFFF),
    nkey: Rgb(0xFFFFFF),
    nkey_ink: Rgb(0x1C1C1E),
    blue_key: Rgb(0x1A62D6),
    edge: Rgb(0xB9BBC0),
    label: Rgb(0x3A3A3C),
    shift: Rgb(0x876400),
    alpha: Rgb(0xB8245F),
    base: Rgb(0x0064A8),
    complex: Rgb(0x6A48C4),
};
const DARK: Theme = Theme {
    lcd: Rgb(0x20261D),
    lcd_edge: Rgb(0x3B4435),
    ink: Rgb(0xE2ECD6),
    ink_dim: Rgb(0x97A28A),
    fkey: Rgb(0x3A3C41),
    fkey_ink: Rgb(0xF5F5F7),
    nkey: Rgb(0x6C6F76),
    nkey_ink: Rgb(0xFFFFFF),
    blue_key: Rgb(0x2B6FE0),
    edge: Rgb(0x55585E),
    label: Rgb(0xE5E5EA),
    shift: Rgb(0xE8C63F),
    alpha: Rgb(0xFF6FA0),
    base: Rgb(0x64BCF5),
    complex: Rgb(0xB49DFF),
};

impl Theme {
    pub fn of(v: &NSView) -> Theme {
        let name = v.effectiveAppearance().name().to_string();
        if name.contains("Dark") { DARK } else { LIGHT }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Face {
    Sans,
    Bold,
    /// Değişkenler: serif italik
    Math,
    Serif,
}

pub fn font(face: Face, size: f64) -> Retained<NSFont> {
    let named = |n: &str| {
        NSFont::fontWithName_size(&NSString::from_str(n), size)
            .unwrap_or_else(|| NSFont::systemFontOfSize(size))
    };
    unsafe {
        match face {
            Face::Sans => NSFont::monospacedDigitSystemFontOfSize_weight(size, NSFontWeightRegular),
            Face::Bold => NSFont::systemFontOfSize_weight(size, NSFontWeightSemibold),
            Face::Math => named("TimesNewRomanPS-BoldItalicMT"),
            Face::Serif => named("TimesNewRomanPSMT"),
        }
    }
}
