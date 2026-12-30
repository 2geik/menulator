//! Tuşlar: fx-991EX dizilimi. Her tuş, üstündeki sarı/pembe yazıları da kapsayan
//! gerçek bir NSButton'dır; yazıya tıklamak da tuşa basar.

use super::app;
use super::layout::{self, draw_text, fill_round, measure};
use super::theme::{Face, Rgb, Theme};
use calc::expr::{Node, Row, Tok, Tpl, Var};
use calc::machine::{Key, Mode};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::Cell;

#[derive(Clone)]
pub enum Cap {
    T(&'static str),
    R(Row),
}
use Cap::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Tint {
    Shift,
    Alpha,
    Base,
    Complex,
    Plain,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Round,
    Arrow,
    Func,
    Num,
    Blue,
}

pub struct Spec {
    pub key: Key,
    /// VoiceOver adı
    name: &'static str,
    kind: Kind,
    cap: Cap,
    legends: Vec<(Cap, Tint)>,
    frame: NSRect,
}

pub const WIDTH: f64 = 408.0;
pub const LCD_H: f64 = 142.0;
const M: f64 = 14.0;
const GAP: f64 = 8.0;
const LEG: f64 = 16.0;
const FUNC_H: f64 = 34.0;
const NUM_H: f64 = 42.0;
const TOP: f64 = M + LCD_H + 8.0;
pub const HEIGHT: f64 = TOP + 5.0 * (LEG + FUNC_H + 4.0) + 4.0 * (LEG + NUM_H + 4.0) + M - 4.0;

pub fn lcd_frame() -> NSRect {
    rect(M, M, WIDTH - 2.0 * M, LCD_H)
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub fn specs() -> Vec<Spec> {
    use Tint::*;
    let t = |x: Tok| Node::T(x);
    let x = || t(Tok::Var(Var::X));
    let e = |k: Tpl| Node::tpl(k);
    let b = |s: &'static str| Node::Txt(s.into());
    let sup = |s: &'static str| Node::B(Tpl::Pow, vec![vec![b(s)]]);
    let inv = |s: &'static str| R(vec![b(s), sup("−1")]);

    // Üst bölge ve fonksiyon satırları: 6 sütun
    let cw = (WIDTH - 2.0 * M - 5.0 * GAP) / 6.0;
    let cx = |c: usize| M + c as f64 * (cw + GAP);
    let fy = |r: usize| TOP + r as f64 * (LEG + FUNC_H + 4.0);
    let mut v = vec![];
    let mut f = |r: usize, c: usize, key, name, cap, legends| {
        let kind = if r == 0 { Kind::Round } else { Kind::Func };
        v.push(Spec { key, name, kind, cap, legends, frame: rect(cx(c), fy(r), cw, LEG + FUNC_H) });
    };
    f(0, 0, Key::Shift, "SHIFT", T(""), vec![(T("SHIFT"), Shift)]);
    f(0, 1, Key::Alpha, "ALPHA", T(""), vec![(T("ALPHA"), Alpha)]);
    f(0, 4, Key::Menu, "MENU", T(""), vec![(T("MENU"), Plain), (T("SETUP"), Shift)]);
    f(0, 5, Key::On, "ON", T(""), vec![(T("ON"), Plain)]);

    f(1, 0, Key::Optn, "OPTN", T("OPTN"), vec![(T("QR"), Shift)]);
    f(1, 1, Key::Calc, "CALC", T("CALC"), vec![(T("SOLVE"), Shift), (T("="), Alpha)]);
    f(1, 4, Key::Integ, "integral", R(vec![e(Tpl::Int)]), vec![(T("d/dx"), Shift), (T(":"), Alpha)]);
    f(1, 5, Key::X, "x", R(vec![x()]), vec![(T("Σ"), Shift)]);

    f(2, 0, Key::Frac, "kesir", R(vec![e(Tpl::Frac)]), vec![(T("a b/c"), Shift)]);
    f(2, 1, Key::Sqrt, "karekök", R(vec![e(Tpl::Sqrt)]), vec![(R(vec![e(Tpl::Cbrt)]), Shift)]);
    f(2, 2, Key::Sq, "x kare", R(vec![x(), t(Tok::Sq)]), vec![(R(vec![x(), t(Tok::Cube)]), Shift), (T("DEC"), Base)]);
    f(2, 3, Key::Pow, "üs", R(vec![x(), e(Tpl::Pow)]), vec![(R(vec![e(Tpl::Root)]), Shift), (T("HEX"), Base)]);
    f(2, 4, Key::Log, "log taban", R(vec![e(Tpl::LogB)]), vec![(R(vec![e(Tpl::Exp10)]), Shift), (T("BIN"), Base)]);
    f(2, 5, Key::Ln, "ln", T("ln"), vec![(R(vec![e(Tpl::ExpE)]), Shift), (T("OCT"), Base)]);

    f(3, 0, Key::Neg, "eksi işareti", T("(−)"), vec![(T("log"), Shift), (T("A"), Alpha)]);
    f(3, 1, Key::Dms, "derece dakika saniye", T("° ’ ”"), vec![(T("FACT"), Shift), (T("B"), Alpha)]);
    f(3, 2, Key::Inv, "x üzeri eksi bir", R(vec![x(), t(Tok::Inv)]), vec![(R(vec![x(), t(Tok::Fact)]), Shift), (T("C"), Alpha)]);
    f(3, 3, Key::Sin, "sin", T("sin"), vec![(inv("sin"), Shift), (T("D"), Alpha)]);
    f(3, 4, Key::Cos, "cos", T("cos"), vec![(inv("cos"), Shift), (T("E"), Alpha)]);
    f(3, 5, Key::Tan, "tan", T("tan"), vec![(inv("tan"), Shift), (T("F"), Alpha)]);

    f(4, 0, Key::Sto, "STO", T("STO"), vec![(T("RECALL"), Shift)]);
    f(4, 1, Key::Eng, "ENG", T("ENG"), vec![(T("∠"), Complex), (T("←"), Shift), (R(vec![t(Tok::I)]), Complex)]);
    f(4, 2, Key::LPar, "aç parantez", T("("), vec![(T("Abs"), Shift)]);
    f(4, 3, Key::RPar, "kapa parantez", T(")"), vec![(T(","), Shift), (R(vec![x()]), Alpha)]);
    f(4, 4, Key::SD, "S D dönüşümü", T("S⇔D"), vec![(T("a b/c⇔d/c"), Shift), (R(vec![t(Tok::Var(Var::Y))]), Alpha)]);
    f(4, 5, Key::MPlus, "M artı", T("M+"), vec![(T("M−"), Shift), (T("M"), Alpha)]);

    // Yön tuşları: orta iki sütun, iki satır yüksekliğinde
    let (dx, dw) = (cx(2), 2.0 * cw + GAP);
    let (dy, dh) = (fy(0) + 8.0, 2.0 * (LEG + FUNC_H) + 4.0 - 10.0);
    let side = 38.0;
    let mid = dw - 2.0 * side - 8.0;
    let mut arrow = |key, name, cap, fr| {
        v.push(Spec { key, name, kind: Kind::Arrow, cap: T(cap), legends: vec![], frame: fr });
    };
    let hh = (dh - 4.0) / 2.0;
    arrow(Key::Left, "sol", "◀", rect(dx, dy + 14.0, side, dh - 28.0));
    arrow(Key::Up, "yukarı", "▲", rect(dx + side + 4.0, dy, mid, hh));
    arrow(Key::Down, "aşağı", "▼", rect(dx + side + 4.0, dy + hh + 4.0, mid, hh));
    arrow(Key::Right, "sağ", "▶", rect(dx + side + 8.0 + mid, dy + 14.0, side, dh - 28.0));

    // Rakam bölümü: 5 sütun
    let nw = (WIDTH - 2.0 * M - 4.0 * GAP) / 5.0;
    let ny0 = fy(5);
    let mut n = |r: usize, c: usize, key, name, cap, legends| {
        let kind = if matches!(key, Key::Del | Key::Ac) { Kind::Blue } else { Kind::Num };
        let fr = rect(
            M + c as f64 * (nw + GAP),
            ny0 + r as f64 * (LEG + NUM_H + 4.0),
            nw,
            LEG + NUM_H,
        );
        v.push(Spec { key, name, kind, cap, legends, frame: fr });
    };
    n(0, 0, Key::D(7), "7", T("7"), vec![(T("CONST"), Shift)]);
    n(0, 1, Key::D(8), "8", T("8"), vec![(T("CONV"), Shift)]);
    n(0, 2, Key::D(9), "9", T("9"), vec![(T("RESET"), Shift)]);
    n(0, 3, Key::Del, "DEL", T("DEL"), vec![(T("INS"), Shift), (T("UNDO"), Alpha)]);
    n(0, 4, Key::Ac, "AC", T("AC"), vec![(T("OFF"), Shift)]);
    n(1, 0, Key::D(4), "4", T("4"), vec![]);
    n(1, 1, Key::D(5), "5", T("5"), vec![]);
    n(1, 2, Key::D(6), "6", T("6"), vec![]);
    n(1, 3, Key::Mul, "çarpı", T("×"), vec![(T("nPr"), Shift)]);
    n(1, 4, Key::Div, "bölü", T("÷"), vec![(T("nCr"), Shift)]);
    n(2, 0, Key::D(1), "1", T("1"), vec![]);
    n(2, 1, Key::D(2), "2", T("2"), vec![]);
    n(2, 2, Key::D(3), "3", T("3"), vec![]);
    n(2, 3, Key::Add, "artı", T("+"), vec![(T("Pol"), Shift)]);
    n(2, 4, Key::Sub, "eksi", T("−"), vec![(T("Rec"), Shift)]);
    n(3, 0, Key::D(0), "0", T("0"), vec![(T("Rnd"), Shift)]);
    n(3, 1, Key::Dot, "nokta", T("•"), vec![(T("Ran#"), Shift), (T("RanInt"), Alpha)]);
    n(3, 2, Key::Exp, "çarpı on üzeri x", R(vec![b("×10"), Node::B(Tpl::Pow, vec![vec![x()]])]), vec![(R(vec![t(Tok::Pi)]), Shift), (R(vec![t(Tok::E)]), Alpha)]);
    n(3, 3, Key::Ans, "Ans", T("Ans"), vec![(T("%"), Shift)]);
    n(3, 4, Key::Eq, "eşittir", T("="), vec![(T("≈"), Shift)]);
    v
}

pub struct Ivars {
    spec: Spec,
    shift: Cell<bool>,
    alpha: Cell<bool>,
    mode: Cell<Mode>,
    /// Klavyeden basılınca kısa süre basılı görünür
    flash: Cell<bool>,
}

define_class!(
    // SAFETY: NSButton alt sınıfı; Drop yok.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "MenulatorKey"]
    #[ivars = Ivars]
    pub struct KeyButton;

    impl KeyButton {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _e: Option<&NSEvent>) -> bool {
            true
        }
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _r: NSRect) {
            self.draw();
        }
        #[unsafe(method(keyPressed:))]
        fn key_pressed(&self, _s: Option<&AnyObject>) {
            app::send(app::Msg::Key(self.ivars().spec.key));
        }
        #[unsafe(method(endFlash))]
        fn end_flash(&self) {
            self.ivars().flash.set(false);
            NSView::setNeedsDisplay(self, true);
        }
    }
);

impl KeyButton {
    pub fn new(mtm: MainThreadMarker, spec: Spec) -> Retained<Self> {
        let frame = spec.frame;
        let name = NSString::from_str(spec.name);
        let this = Self::alloc(mtm).set_ivars(Ivars {
            spec,
            shift: Cell::new(false),
            alpha: Cell::new(false),
            mode: Cell::new(Mode::Calculate),
            flash: Cell::new(false),
        });
        let v: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        v.setButtonType(NSButtonType::MomentaryPushIn);
        v.setBordered(false);
        v.setTitle(ns_string!(""));
        v.setRefusesFirstResponder(true);
        v.setAccessibilityLabel(Some(&name));
        unsafe {
            v.setTarget(Some(&v));
            v.setAction(Some(sel!(keyPressed:)));
        }
        v
    }
    pub fn key(&self) -> Key {
        self.ivars().spec.key
    }
    pub fn set_state(&self, shift: bool, alpha: bool, mode: Mode) {
        let i = self.ivars();
        let old = (i.shift.replace(shift), i.alpha.replace(alpha), i.mode.replace(mode));
        if old != (shift, alpha, mode) {
            NSView::setNeedsDisplay(self, true);
        }
    }
    pub fn flash(&self) {
        self.ivars().flash.set(true);
        NSView::setNeedsDisplay(self, true);
        unsafe {
            let _: () = msg_send![self, performSelector: sel!(endFlash), withObject: None::<&AnyObject>, afterDelay: 0.1f64];
        }
    }

    fn draw(&self) {
        let th = Theme::of(self);
        let i = self.ivars();
        let s = &i.spec;
        let b = self.bounds();
        let down = self.isHighlighted() || i.flash.get();
        let lit = (s.key == Key::Shift && i.shift.get()) || (s.key == Key::Alpha && i.alpha.get());

        let leg = if s.kind == Kind::Arrow { 0.0 } else { LEG };
        let mut cap = rect(0.5, leg, b.size.width - 1.0, b.size.height - leg - 1.0);
        let (fill, ink, radius, size) = match s.kind {
            Kind::Round => {
                let d = cap.size.height;
                cap = rect((b.size.width - d) / 2.0, leg, d, d);
                (th.nkey, th.nkey_ink, d / 2.0, 0.0)
            }
            Kind::Arrow => (th.nkey, th.nkey_ink, 10.0, 11.0),
            Kind::Func => (th.fkey, th.fkey_ink, 8.0, 15.0),
            Kind::Num => (th.nkey, th.nkey_ink, 9.0, 23.0),
            Kind::Blue => (th.blue_key, Rgb(0xFFFFFF), 9.0, 18.0),
        };
        let fill = match s.key {
            Key::Shift if lit => th.shift,
            Key::Alpha if lit => th.alpha,
            _ => fill,
        };
        // Kenar + yüzey; basılıyken 1 pt aşağı iner ve koyulaşır
        let shadow = rect(cap.origin.x, cap.origin.y + 1.0, cap.size.width, cap.size.height);
        fill_round(shadow, radius, &th.edge.ns());
        let mut face = cap;
        face.size.height -= 0.5;
        if down {
            face.origin.y += 1.0;
        }
        fill_round(face, radius, &fill.ns());
        if matches!(s.kind, Kind::Num | Kind::Round | Kind::Arrow) {
            // Beyaz tuşlar açık zeminde kaybolmasın
            let line = rect(
                face.origin.x + 0.5,
                face.origin.y + 0.5,
                face.size.width - 1.0,
                face.size.height - 1.0,
            );
            th.edge.ns().setStroke();
            let p = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                line,
                radius - 0.5,
                radius - 0.5,
            );
            p.setLineWidth(1.0);
            p.stroke();
        }
        if down {
            fill_round(face, radius, &NSColor::colorWithSRGBRed_green_blue_alpha(0.0, 0.0, 0.0, 0.22));
        }
        if s.kind == Kind::Round {
            let r = 4.0;
            let c = NSPoint::new(face.origin.x + radius - r, face.origin.y + radius - r);
            let dot = NSRect::new(c, NSSize::new(2.0 * r, 2.0 * r));
            let tint = match s.key {
                Key::Shift if !lit => th.shift.ns(),
                Key::Alpha if !lit => th.alpha.ns(),
                Key::Shift | Key::Alpha => th.lcd.ns(),
                _ => th.nkey_ink.alpha(0.45),
            };
            fill_round(dot, r, &tint);
        }

        let mid = face.origin.y + face.size.height / 2.0;
        let cx = face.origin.x + face.size.width / 2.0;
        match &s.cap {
            T(t) if !t.is_empty() => {
                let long = t.chars().count() > 1;
                let z = if s.kind == Kind::Num && long { 18.0 } else { size };
                let f = if s.kind == Kind::Num && !long { Face::Sans } else { Face::Bold };
                let w = measure(t, f, z);
                // Yazıların görsel ortası büyük harf yüksekliğinin yarısıdır
                draw_text(t, cx - w / 2.0, mid + z * 0.36, f, z, &ink.ns());
            }
            T(_) => {}
            R(r) => {
                let mut z = if s.kind == Kind::Num { 18.0 } else { 16.0 };
                let mut k = layout::row(r, z, None, true);
                while k.asc + k.desc > face.size.height - 5.0 && z > 8.0 {
                    z -= 0.5;
                    k = layout::row(r, z, None, true);
                }
                k.draw(cx - k.w / 2.0, mid + (k.asc - k.desc) / 2.0, ink, ink);
            }
        }
        self.draw_legends(&th, b.size.width);
    }

    fn draw_legends(&self, th: &Theme, w: f64) {
        let i = self.ivars();
        let s = &i.spec;
        if s.legends.is_empty() {
            return;
        }
        enum L {
            Text(&'static str, f64),
            Math(layout::Block),
        }
        let mut z = 11.0;
        let (items, total) = loop {
            let items: Vec<_> = s
                .legends
                .iter()
                .map(|(c, t)| match c {
                    T(x) => (L::Text(x, measure(x, Face::Bold, z)), *t),
                    R(r) => {
                        let mut q = z + 0.5;
                        let mut k = layout::row(r, q, None, true);
                        while k.asc + k.desc > LEG && q > 6.0 {
                            q -= 0.5;
                            k = layout::row(r, q, None, true);
                        }
                        (L::Math(k), *t)
                    }
                })
                .collect();
            let total: f64 = items
                .iter()
                .map(|(l, _)| match l {
                    L::Text(_, w) => *w,
                    L::Math(k) => k.w,
                })
                .sum();
            if total + 4.0 * (items.len() - 1) as f64 <= w || z <= 7.0 {
                break (items, total);
            }
            z -= 0.5;
        };
        let n = items.len() as f64;
        let gap = if n > 1.0 { ((w - total) / (n + 0.5)).clamp(3.0, 12.0) } else { 0.0 };
        let mut x = (w - total - gap * (n - 1.0)) / 2.0;
        for (l, t) in items {
            let c = match t {
                Tint::Shift => th.shift,
                Tint::Alpha => th.alpha,
                Tint::Base => th.base,
                Tint::Complex => th.complex,
                Tint::Plain => th.label,
            };
            // O an geçerli olmayan yazılar soluklaşır
            let on = if i.shift.get() {
                t == Tint::Shift || (t == Tint::Complex && i.mode.get() == Mode::Complex)
            } else if i.alpha.get() {
                t == Tint::Alpha
            } else {
                match t {
                    Tint::Base => i.mode.get() == Mode::BaseN,
                    Tint::Complex => i.mode.get() == Mode::Complex,
                    _ => true,
                }
            };
            let c = if on { c } else { blend(c, th) };
            match l {
                L::Text(s, lw) => {
                    draw_text(s, x, 11.5, Face::Bold, z, &c.ns());
                    x += lw + gap;
                }
                L::Math(k) => {
                    let y = (LEG + k.asc - k.desc) / 2.0 - 0.5;
                    k.draw(x, y, c, c);
                    x += k.w + gap;
                }
            }
        }
    }
}

/// Soluk hâli: gövde rengine doğru karıştır
fn blend(c: Rgb, th: &Theme) -> Rgb {
    let bg = if th.lcd.0 > 0x808080 { 0xE9E9EB } else { 0x2C2C2E };
    let m = |s: u32| (((c.0 >> s) & 255) * 45 + ((bg >> s) & 255) * 55) / 100;
    Rgb(m(16) << 16 | m(8) << 8 | m(0))
}
