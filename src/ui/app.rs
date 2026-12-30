//! Menü çubuğu öğesi, popover ve hesap iş parçacığı.

use super::keypad::{self, KeyButton};
use super::lcd::Lcd;
use calc::machine::{Act, Key, Machine, Mode, Screen};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::OnceCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub enum Msg {
    Key(Key),
    Act(Act),
    Char(char),
    Copy,
    Paste(String),
}

struct Ui {
    item: Retained<NSStatusItem>,
    popover: Retained<NSPopover>,
    root: Retained<Root>,
    lcd: Retained<Lcd>,
    keys: Vec<Retained<KeyButton>>,
    tx: Sender<Msg>,
    busy: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

thread_local! {
    /// Yalnızca ana iş parçacığında dolar.
    static UI: OnceCell<Ui> = const { OnceCell::new() };
}
fn ui(f: impl FnOnce(&Ui)) {
    UI.with(|u| {
        if let Some(u) = u.get() {
            f(u)
        }
    });
}

pub fn send(m: Msg) {
    ui(|u| {
        // Uzun hesap sürerken AC onu durdurur; kuyruğa ayrıca girmez.
        let stop = matches!(m, Msg::Key(Key::Ac | Key::On) | Msg::Act(Act::Clear));
        if stop && u.busy.load(Ordering::Relaxed) {
            u.cancel.store(true, Ordering::Relaxed);
            return;
        }
        let _ = u.tx.send(m);
    });
}

// ---------------------------------------------------------------- Hesap iş parçacığı

fn state_file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/Menulator/state"))
}

fn publish(s: Screen) {
    DispatchQueue::main().exec_async(move || {
        ui(|u| {
            for k in &u.keys {
                k.set_state(s.shift, s.alpha, s.mode.unwrap_or(Mode::Calculate));
            }
            u.lcd.update(s);
        })
    });
}

fn worker(rx: Receiver<Msg>, cancel: Arc<AtomicBool>, busy: Arc<AtomicBool>) {
    let mut m = Machine::new(cancel);
    let file = state_file();
    if let Some(t) = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()) {
        m.load(&t);
    }
    let mut saved = m.save();
    let last = Arc::new(Mutex::new(Screen::default()));
    {
        // Hesap 0.2 sn'yi aşarsa ekranda belirt
        let (last, busy) = (last.clone(), busy.clone());
        m.ctx.on_slow = Some((
            Duration::from_millis(200),
            Box::new(move || {
                busy.store(true, Ordering::Relaxed);
                let mut s = last.lock().unwrap().clone();
                s.busy = true;
                publish(s);
            }),
        ));
    }
    let show = |m: &Machine| {
        let s = m.screen();
        *last.lock().unwrap() = s.clone();
        publish(s);
    };
    show(&m);
    while let Ok(msg) = rx.recv() {
        // Beklenmedik bir hata uygulamayı düşürmesin.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match msg {
            Msg::Key(k) => m.press(k),
            Msg::Act(a) => m.act(a),
            Msg::Char(c) => m.type_char(c),
            Msg::Paste(t) => {
                for c in t.trim().chars().take(400).filter(|c| !c.is_whitespace()) {
                    if !matches!(c, '=') {
                        m.type_char(c);
                    }
                }
                false
            }
            Msg::Copy => {
                if let Some(t) = m.copy_text() {
                    DispatchQueue::main().exec_async(move || {
                        let p = NSPasteboard::generalPasteboard();
                        p.clearContents();
                        let kind = unsafe { NSPasteboardTypeString };
                        p.setString_forType(&NSString::from_str(&t), kind);
                    });
                }
                false
            }
        }));
        busy.store(false, Ordering::Relaxed);
        let off = r.unwrap_or_else(|_| {
            m.act(Act::Clear);
            false
        });
        show(&m);
        if off {
            DispatchQueue::main().exec_async(|| ui(|u| u.popover.close()));
        }
        let now = m.save();
        if now != saved
            && let Some(f) = &file
        {
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            // Yarım dosya kalmasın: önce geçici dosyaya yaz
            let tmp = f.with_extension("tmp");
            if std::fs::write(&tmp, &now).and_then(|_| std::fs::rename(&tmp, f)).is_ok() {
                saved = now;
            }
        }
    }
}

// ---------------------------------------------------------------- Kök görünüm (klavye)

define_class!(
    // SAFETY: NSView alt sınıfı; Drop yok.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "MenulatorRoot"]
    pub struct Root;

    impl Root {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts(&self) -> bool {
            true
        }
        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            key_down(e);
        }
        #[unsafe(method(performKeyEquivalent:))]
        fn key_equivalent(&self, e: &NSEvent) -> bool {
            command_key(e, self.mtm())
        }
    }
);

fn command_key(e: &NSEvent, mtm: MainThreadMarker) -> bool {
    let f = e.modifierFlags();
    if !f.contains(NSEventModifierFlags::Command) {
        return false;
    }
    let c = e.charactersIgnoringModifiers().map(|s| s.to_string()).unwrap_or_default();
    match c.as_str() {
        "c" => send(Msg::Copy),
        "v" => {
            let p = NSPasteboard::generalPasteboard();
            if let Some(s) = p.stringForType(unsafe { NSPasteboardTypeString }) {
                send(Msg::Paste(s.to_string()));
            }
        }
        "z" => send(Msg::Act(Act::Undo)),
        "q" => {
            NSApplication::sharedApplication(mtm).terminate(None);
        }
        _ => return false,
    }
    true
}

fn key_down(e: &NSEvent) {
    let key = match e.keyCode() {
        123 => Some(Key::Left),
        124 => Some(Key::Right),
        125 => Some(Key::Down),
        126 => Some(Key::Up),
        51 | 117 => Some(Key::Del),
        36 | 76 => Some(Key::Eq),
        71 => Some(Key::Ac), // Clear (sayısal tuş takımı)
        _ => None,
    };
    if e.keyCode() == 53 {
        // Esc: ekran doluysa AC, boşsa kapat
        ui(|u| {
            if u.lcd.is_blank() {
                u.popover.close();
            } else {
                send(Msg::Key(Key::Ac));
                flash(Key::Ac);
            }
        });
        return;
    }
    if let Some(k) = key {
        flash(k);
        send(Msg::Key(k));
        return;
    }
    let Some(s) = e.characters() else { return };
    for c in s.to_string().chars().filter(|c| !c.is_control()) {
        if let Some(k) = key_for(c) {
            flash(k);
        }
        send(Msg::Char(c));
    }
}
fn key_for(c: char) -> Option<Key> {
    Some(match c {
        '0'..='9' => Key::D(c as u8 - b'0'),
        '+' => Key::Add,
        '-' => Key::Sub,
        '*' => Key::Mul,
        '/' => Key::Div,
        '(' => Key::LPar,
        ')' => Key::RPar,
        '.' | ',' => Key::Dot,
        '=' => Key::Eq,
        '^' => Key::Pow,
        'x' => Key::X,
        's' => Key::Sin,
        'c' => Key::Cos,
        't' => Key::Tan,
        'l' => Key::Ln,
        'r' => Key::Sqrt,
        'a' => Key::Ans,
        _ => return None,
    })
}
fn flash(k: Key) {
    ui(|u| {
        if let Some(b) = u.keys.iter().find(|b| b.key() == k) {
            b.flash()
        }
    });
}

// ---------------------------------------------------------------- Uygulama

define_class!(
    // SAFETY: NSObject alt sınıfı; Drop yok.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MenulatorDelegate"]
    #[ivars = ()]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _n: &NSNotification) {
            build(self);
        }
    }

    impl Delegate {
        #[unsafe(method(toggle:))]
        fn toggle(&self, _s: Option<&AnyObject>) {
            let mtm = self.mtm();
            let app = NSApplication::sharedApplication(mtm);
            let right = app.currentEvent().is_some_and(|e| {
                e.r#type() == NSEventType::RightMouseDown
                    || e.modifierFlags().contains(NSEventModifierFlags::Control)
            });
            ui(|u| {
                let Some(b) = u.item.button(mtm) else { return };
                if right {
                    let menu = NSMenu::new(mtm);
                    let q = unsafe {
                        NSMenuItem::initWithTitle_action_keyEquivalent(
                            NSMenuItem::alloc(mtm),
                            ns_string!("Menulator’dan Çık"),
                            Some(sel!(terminate:)),
                            ns_string!("q"),
                        )
                    };
                    menu.addItem(&q);
                    let at = NSPoint::new(0.0, b.bounds().size.height + 4.0);
                    menu.popUpMenuPositioningItem_atLocation_inView(None, at, Some(&b));
                } else if u.popover.isShown() {
                    u.popover.close();
                } else {
                    show(u, &b, &app);
                }
            });
        }
    }
);

fn show(u: &Ui, b: &NSStatusBarButton, app: &NSApplication) {
    u.popover.showRelativeToRect_ofView_preferredEdge(b.bounds(), b, NSRectEdge::MinY);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    if let Some(w) = u.root.window() {
        w.makeKeyWindow();
        w.makeFirstResponder(Some(&u.root));
    }
}

/// Menü çubuğu simgesi: küçük bir hesap makinesi (şablon görsel)
fn icon() -> Retained<NSImage> {
    let draw = block2::RcBlock::new(|_r: NSRect| {
        let c = NSColor::blackColor();
        c.setStroke();
        let r = |x: f64, y: f64, w: f64, h: f64| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        let body = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r(3.2, 1.2, 11.6, 15.6), 2.6, 2.6);
        body.setLineWidth(1.4);
        body.stroke();
        super::layout::fill_round(r(5.7, 11.2, 6.6, 2.9), 0.8, &c);
        for row in 0..3 {
            for col in 0..3 {
                super::layout::fill_round(
                    r(5.7 + 2.5 * col as f64, 3.6 + 2.4 * row as f64, 1.6, 1.5),
                    0.5,
                    &c,
                );
            }
        }
        true.into()
    });
    let i = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(18.0, 18.0), false, &draw);
    i.setTemplate(true);
    i
}

fn view_tree(mtm: MainThreadMarker) -> (Retained<Root>, Retained<Lcd>, Vec<Retained<KeyButton>>) {
    let size = NSSize::new(keypad::WIDTH, keypad::HEIGHT);
    let frame = NSRect::new(NSPoint::ZERO, size);
    let root: Retained<Root> = unsafe { msg_send![Root::alloc(mtm), initWithFrame: frame] };
    let lcd = Lcd::new(mtm, keypad::lcd_frame());
    root.addSubview(&lcd);
    let keys: Vec<_> = keypad::specs().into_iter().map(|s| KeyButton::new(mtm, s)).collect();
    for k in &keys {
        root.addSubview(k);
    }
    (root, lcd, keys)
}

fn build(d: &Delegate) {
    let mtm = d.mtm();
    let (root, lcd, keys) = view_tree(mtm);
    let vc = NSViewController::new(mtm);
    vc.setView(&root);
    let popover = NSPopover::new(mtm);
    popover.setContentViewController(Some(&vc));
    popover.setContentSize(root.frame().size);
    popover.setBehavior(NSPopoverBehavior::Transient);

    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
    if let Some(b) = item.button(mtm) {
        b.setImage(Some(&icon()));
        b.setToolTip(Some(ns_string!("Menulator")));
        b.setAccessibilityLabel(Some(ns_string!("Menulator")));
        unsafe {
            b.setTarget(Some(d));
            b.setAction(Some(sel!(toggle:)));
        }
        b.sendActionOn(NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown);
    }

    let (tx, rx) = channel();
    let (busy, cancel) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (b2, c2) = (busy.clone(), cancel.clone());
    UI.with(|u| {
        let _ = u.set(Ui { item, popover, root, lcd, keys, tx, busy, cancel });
    });
    std::thread::Builder::new()
        .name("hesap".into())
        .stack_size(8 << 20)
        .spawn(move || worker(rx, c2, b2))
        .expect("iş parçacığı");
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("ana iş parçacığı");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let d: Retained<Delegate> = {
        let this = Delegate::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    };
    app.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*d)));
    app.run();
}

/// `menulator --snapshot dosya.png light|dark tuşlar…`: arayüzü ekrana açmadan PNG'ye çizer.
#[cfg(feature = "snapshot")]
pub fn snapshot(args: &[String]) {
    let mtm = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mtm);
    let name = unsafe {
        if args[1] == "dark" { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua }
    };
    app.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
    let (root, lcd, keys) = view_tree(mtm);
    let w = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            root.frame(),
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { w.setReleasedWhenClosed(false) };
    let bg = NSBox::new(mtm);
    bg.setBoxType(NSBoxType::Custom);
    bg.setFillColor(&NSColor::windowBackgroundColor());
    bg.setBorderWidth(0.0);
    bg.setContentViewMargins(NSSize::new(0.0, 0.0));
    bg.setFrame(root.frame());
    w.setContentView(Some(&bg));
    bg.addSubview(&root);
    let mut m = Machine::new(Arc::default());
    for k in &args[2..] {
        m.press(Key::parse(k).unwrap());
    }
    let s = m.screen();
    for k in &keys {
        k.set_state(s.shift, s.alpha, m.mode);
    }
    lcd.update(s);
    let root = bg;
    let rep = root.bitmapImageRepForCachingDisplayInRect(root.bounds()).unwrap();
    root.cacheDisplayInRect_toBitmapImageRep(root.bounds(), &rep);
    let png = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    std::fs::write(&args[0], png.unwrap().to_vec()).unwrap();
}

/// `menulator --selftest dosya.png`: gerçek menü çubuğu düğmesi, popover, tuş ve klavye
/// olaylarıyla uçtan uca deneme. Sonuçları yazar ve çıkar.
#[cfg(feature = "snapshot")]
pub fn selftest(png: String) {
    fn on_main<T: Send + 'static>(f: impl FnOnce(&Ui) -> T + Send + 'static) -> T {
        let (tx, rx) = channel();
        DispatchQueue::main().exec_async(move || ui(|u| tx.send(f(u)).unwrap()));
        rx.recv().unwrap()
    }
    let nap = |ms| std::thread::sleep(Duration::from_millis(ms));
    let click_item = || {
        on_main(|u| unsafe {
            u.item.button(MainThreadMarker::new().unwrap()).unwrap().performClick(None)
        })
    };
    let lcd = || {
        on_main(|u| {
            let v: Option<Retained<NSString>> = unsafe { msg_send![&u.lcd, accessibilityValue] };
            v.map(|s| s.to_string()).unwrap_or_default()
        })
    };
    // Tuşu ekrandaki konumundan bulup (hitTest) tıklar: dizilim ve tıklama alanı da sınanır
    let click = move |keys: &str| {
        for k in keys.split_whitespace() {
            let k = Key::parse(k).unwrap();
            on_main(move |u| {
                let b = u.keys.iter().find(|b| b.key() == k).unwrap();
                let f = b.frame();
                let p = NSPoint::new(
                    f.origin.x + f.size.width / 2.0,
                    f.origin.y + f.size.height / 2.0,
                );
                let sup = unsafe { u.root.superview() }.unwrap();
                let hit = u.root.hitTest(sup.convertPoint_fromView(p, Some(&u.root))).unwrap();
                assert!(std::ptr::eq(&*hit, &***b as *const NSButton as *const NSView), "{k:?}");
                unsafe { b.performClick(None) };
            });
        }
        nap(150);
    };
    let typed = move |s: &'static str| {
        for c in s.chars() {
            on_main(move |u| {
                let w = u.root.window().unwrap();
                let code = match c {
                    '\r' => 36,
                    '\u{1b}' => 53,
                    '\u{7f}' => 51,
                    _ => 999,
                };
                let t = NSString::from_str(&c.to_string());
                let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                    NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0,
                    w.windowNumber(), None, &t, &t, false, code).unwrap();
                w.sendEvent(&e);
            });
        }
        nap(150);
    };
    std::thread::spawn(move || {
        nap(800);
        let mut bad = 0;
        let mut check = |what: &str, got: String, want: &str| {
            let ok = got == want;
            bad += !ok as i32;
            println!("{} {what}: {got}{}", if ok { "✓" } else { "✗" }, if ok { String::new() } else { format!("  (beklenen {want})") });
        };
        let shown = || on_main(|u| u.popover.isShown()).to_string();
        check("başta kapalı", shown(), "false");
        click_item();
        nap(500);
        check("simgeye tıklayınca açıldı", shown(), "true");
        let first = on_main(|u| {
            let w = u.root.window().unwrap();
            w.firstResponder().is_some_and(|r| std::ptr::eq(&*r as *const _ as *const u8, &*u.root as *const _ as *const u8))
        });
        check("klavye odağı", first.to_string(), "true");
        let place = on_main(|u| {
            let w = u.root.window().unwrap();
            let (f, s) = (w.frame(), w.screen().unwrap().visibleFrame());
            println!("  pencere {:?} görünür ekran {:?}", f, s);
            (f.origin.y >= s.origin.y - 1.0).to_string()
        });
        check("ekrana sığıyor", place, "true");
        click("ac sin 3 0 ) =");
        check("sin(30)", lcd(), "1/2");
        click("sd");
        check("S⇔D", lcd(), "0.5");
        click("ac int x sq > 1 > 5 =");
        check("∫x² 1..5", lcd(), "124/3");
        click("ac S sqrt 2 7 =");
        check("∛27", lcd(), "3");
        for k in ["7", "8", "9", "4", "5", "6", "1", "2", "3", "0"] {
            click(&format!("ac {k} ="));
            check(&format!("tuş {k}"), lcd(), k);
        }
        typed("\u{1b}(2+3)*4\r");
        check("klavye (2+3)*4", lcd(), "20");
        typed("/8\r");
        check("klavye Ans/8", lcd(), "5/2");
        typed("\u{1b}12\u{7f}5\r");
        check("klavye silme", lcd(), "15");
        // Uzun hesap: arayüz donmamalı, AC durdurmalı
        click("ac S x ln x ) > 1 > 9 9 9 9 9 9 9 9 =");
        nap(500);
        let t = std::time::Instant::now();
        on_main(|_| ());
        check("uzun hesapta arayüz akıcı", (t.elapsed() < Duration::from_millis(50)).to_string(), "true");
        check("meşgul", on_main(|u| u.busy.load(Ordering::Relaxed)).to_string(), "true");
        click("ac");
        nap(200);
        check("AC durdurdu", on_main(|u| u.busy.load(Ordering::Relaxed)).to_string(), "false");
        click("ac 1 frac 3 > + sqrt 5 =");
        nap(200);
        let png = png.clone();
        on_main(move |u| {
            // Popover çerçevesiyle birlikte
            let v = u.root.window().unwrap().contentView().unwrap();
            let v = unsafe { v.superview() }.unwrap_or(v);
            let rep = v.bitmapImageRepForCachingDisplayInRect(v.bounds()).unwrap();
            v.cacheDisplayInRect_toBitmapImageRep(v.bounds(), &rep);
            let d = unsafe {
                rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
            };
            std::fs::write(&png, d.unwrap().to_vec()).unwrap();
        });
        click("S ac");
        nap(500);
        check("OFF kapattı", shown(), "false");
        click_item();
        nap(500);
        check("yeniden açıldı", shown(), "true");
        click_item();
        nap(500);
        check("ikinci tıklama kapattı", shown(), "false");
        println!("{}", if bad == 0 { "HEPSİ GEÇTİ".into() } else { format!("{bad} HATA") });
        std::process::exit(bad);
    });
    run();
}
