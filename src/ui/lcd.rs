//! Hesap makinesinin ekranı.

use super::app;
use super::layout::{self, Block, draw_text, fill_round, measure};
use super::theme::{Face, Theme};
use calc::expr::{Node, Row};
use calc::machine::{Act, Body, Screen};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, RefCell};

#[derive(Default)]
pub struct Ivars {
    screen: RefCell<Screen>,
    /// Uzun ifadelerde yatay kaydırma
    scroll: Cell<f64>,
    items: RefCell<Vec<NSRect>>,
}

define_class!(
    // SAFETY: NSView alt sınıfı; Drop yok.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "MenulatorLCD"]
    #[ivars = Ivars]
    pub struct Lcd;

    impl Lcd {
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
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            let hit = self.ivars().items.borrow().iter().position(|r| {
                p.x >= r.origin.x
                    && p.x < r.origin.x + r.size.width
                    && p.y >= r.origin.y
                    && p.y < r.origin.y + r.size.height
            });
            if let Some(i) = hit {
                app::send(app::Msg::Act(Act::Pick(i)));
            }
        }
    }
);

const PAD: f64 = 12.0;
const STATUS_H: f64 = 18.0;

impl Lcd {
    pub fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        let v: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        v.setAccessibilityElement(true);
        v.setAccessibilityRole(Some(unsafe { NSAccessibilityStaticTextRole }));
        v.setAccessibilityLabel(Some(ns_string!("Ekran")));
        v
    }

    pub fn update(&self, s: Screen) {
        let text = describe(&s);
        unsafe { self.setAccessibilityValue(Some(&NSString::from_str(&text))) };
        *self.ivars().screen.borrow_mut() = s;
        self.setNeedsDisplay(true);
    }

    /// Boş giriş ekranı mı? (Esc bu durumda pencereyi kapatır)
    pub fn is_blank(&self) -> bool {
        matches!(&self.ivars().screen.borrow().body,
            Body::Calc { expr, result, .. } if expr.is_empty() && result.is_empty())
    }

    fn draw(&self) {
        let th = Theme::of(self);
        let s = self.ivars().screen.borrow();
        let b = self.bounds();
        let (w, h) = (b.size.width, b.size.height);
        fill_round(b, 9.0, &th.lcd_edge.ns());
        let inner = NSRect::new(NSPoint::new(1.0, 1.0), NSSize::new(w - 2.0, h - 2.0));
        fill_round(inner, 8.0, &th.lcd.ns());
        NSGraphicsContext::saveGraphicsState_class();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(inner, 8.0, 8.0).addClip();

        // Durum satırı
        let mut x = PAD;
        for t in &s.status {
            let tw = measure(t, Face::Bold, 10.0);
            if matches!(*t, "S" | "A" | "STO" | "INS") {
                let r = NSRect::new(NSPoint::new(x - 3.0, 4.0), NSSize::new(tw + 6.0, 13.0));
                fill_round(r, 3.0, &th.ink.ns());
                draw_text(t, x, 14.0, Face::Bold, 10.0, &th.lcd.ns());
            } else {
                draw_text(t, x, 14.0, Face::Bold, 10.0, &th.ink_dim.ns());
            }
            x += tw + 9.0;
        }
        if s.busy {
            let t = "hesaplanıyor…  AC: durdur";
            let tw = measure(t, Face::Bold, 10.0);
            draw_text(t, w - PAD - tw, 14.0, Face::Bold, 10.0, &th.ink.ns());
        }

        let mut rects = vec![];
        let ink = th.ink.ns();
        match &s.body {
            Body::Calc { expr, cursor, suffix, result, note } => {
                let res_h = if result.is_empty() { 0.0 } else { h * 0.46 };
                let mut row = expr.clone();
                if let Some(t) = suffix {
                    row.push(Node::Txt(t.clone()));
                }
                let cur = cursor.as_ref().map(|c| (&c.path[..], c.pos));
                let empty = row.is_empty();
                let area = h - STATUS_H - 4.0 - res_h;
                if empty {
                    if cursor.is_some() {
                        let blank = vec![Node::Txt(String::new())];
                        let caret = layout::row(&blank, 24.0, Some((&[], 1)), false);
                        caret.draw(PAD, STATUS_H + 26.0, th.ink, th.ink_dim);
                    }
                } else {
                    let mut z = 24.0;
                    let mut blk = layout::row(&row, z, cur, false);
                    while blk.asc + blk.desc > area && z > 13.0 {
                        z *= 0.92;
                        blk = layout::row(&row, z, cur, false);
                    }
                    self.draw_scrolled(&blk, w, STATUS_H + 4.0 + blk.asc.max(z), &th);
                }
                self.draw_result(result, w, h, res_h, &th);
                if let Some(n) = note {
                    draw_text(n, PAD, h - 10.0, Face::Bold, 11.0, &th.ink_dim.ns());
                }
            }
            Body::Prompt { expr, name, value, input, cursor } => {
                let e = layout::fit(expr, 20.0, 10.0, w - 2.0 * PAD, 48.0);
                e.draw(PAD, STATUS_H + 4.0 + e.asc.max(16.0), th.ink_dim, th.ink_dim);
                draw_text(&format!("{name} ="), PAD, h - 40.0, Face::Bold, 18.0, &ink);
                let v = layout::fit(value, 22.0, 11.0, w * 0.6, 44.0);
                v.draw(w - PAD - v.w, h - 40.0, th.ink, th.ink_dim);
                if !input.is_empty() {
                    let i = layout::row(input, 18.0, Some((&cursor.path, cursor.pos)), false);
                    self.draw_scrolled(&i, w, h - 12.0, &th);
                } else {
                    let t = "değer yaz, =";
                    draw_text(t, PAD, h - 12.0, Face::Sans, 11.0, &th.ink_dim.ns());
                }
            }
            Body::List { title, items, page, pages } => {
                draw_text(title, PAD, STATUS_H + 14.0, Face::Bold, 13.0, &ink);
                if *pages > 1 {
                    let t = format!("▼ {}/{}", page + 1, pages);
                    let tw = measure(&t, Face::Bold, 11.0);
                    draw_text(&t, w - PAD - tw, STATUS_H + 14.0, Face::Bold, 11.0, &th.ink_dim.ns());
                }
                let cols = if items.len() > 4 { 2 } else { 1 };
                let rows = items.len().div_ceil(cols).max(4);
                let top = STATUS_H + 21.0;
                let rh = ((h - top - 6.0) / rows as f64).min(23.0);
                let cw = (w - 2.0 * PAD) / cols as f64;
                for (i, t) in items.iter().enumerate() {
                    let (c, r) = (i / rows, i % rows);
                    let (x, y) = (PAD + c as f64 * cw, top + r as f64 * rh);
                    rects.push(NSRect::new(NSPoint::new(x, y), NSSize::new(cw, rh)));
                    let mut z: f64 = 14.0;
                    while measure(t, Face::Sans, z) > cw - 6.0 && z > 8.0 {
                        z -= 0.5;
                    }
                    draw_text(t, x, y + rh * 0.5 + 5.0, Face::Sans, z, &ink);
                }
            }
            Body::Message { title, lines } => {
                draw_text(title, PAD, STATUS_H + 26.0, Face::Bold, 20.0, &ink);
                for (i, l) in lines.iter().enumerate() {
                    let y = STATUS_H + 54.0 + 20.0 * i as f64;
                    draw_text(l, PAD, y, Face::Sans, 14.0, &th.ink_dim.ns());
                }
            }
        }
        *self.ivars().items.borrow_mut() = rects;
        NSGraphicsContext::restoreGraphicsState_class();
    }

    /// İmleç görünür kalacak şekilde yatay kaydırarak çizer.
    fn draw_scrolled(&self, b: &Block, w: f64, y: f64, th: &Theme) {
        let view = w - 2.0 * PAD;
        let mut off = self.ivars().scroll.get().clamp(0.0, (b.w - view).max(0.0));
        if let Some(c) = b.caret {
            off = off.clamp((c - view + 14.0).max(0.0), (c - 14.0).max(0.0));
        } else {
            off = 0.0;
        }
        self.ivars().scroll.set(off);
        b.draw(PAD - off, y, th.ink, th.ink_dim);
        let more = |x: f64, t: &str| {
            let r = NSRect::new(NSPoint::new(x, STATUS_H + 2.0), NSSize::new(PAD - 1.0, 40.0));
            fill_round(r, 0.0, &th.lcd.ns());
            draw_text(t, x + 1.0, STATUS_H + 26.0, Face::Bold, 9.0, &th.ink_dim.ns());
        };
        if off > 1.0 {
            more(1.0, "◀");
        }
        if b.w - off > view + 1.0 {
            more(w - PAD, "▶");
        }
    }

    fn draw_result(&self, result: &[Row], w: f64, h: f64, res_h: f64, th: &Theme) {
        match result {
            [] => {}
            [r] => {
                let b = layout::fit(r, 32.0, 11.0, w - 2.0 * PAD, res_h);
                b.draw(w - PAD - b.w, h - 8.0 - b.desc.max(3.0), th.ink, th.ink_dim);
            }
            many => {
                let each = res_h / many.len() as f64;
                let mut y = h - res_h - 4.0;
                for r in many {
                    let b = layout::fit(r, 22.0, 10.0, w - 2.0 * PAD, each);
                    b.draw(PAD, y + (each + b.asc - b.desc) / 2.0, th.ink, th.ink_dim);
                    y += each;
                }
            }
        }
    }
}

/// VoiceOver için ekran metni
fn describe(s: &Screen) -> String {
    let p = calc::format::plain;
    match &s.body {
        Body::Calc { result, .. } if !result.is_empty() => {
            result.iter().map(p).collect::<Vec<_>>().join(", ")
        }
        Body::Calc { expr, .. } if expr.is_empty() => "boş".into(),
        Body::Calc { .. } => "ifade giriliyor".into(),
        Body::Prompt { name, value, .. } => format!("{name} = {}", p(value)),
        Body::List { title, items, .. } => format!("{title}: {}", items.join(", ")),
        Body::Message { title, .. } => title.clone(),
    }
}
