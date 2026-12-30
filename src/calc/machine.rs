//! Tuş takımı ve ekran durumu. Arayüz `press` / `act` çağırır, `screen` ile çizer.

use crate::basen;
use crate::eval::Ctx;
use crate::expr::*;
use crate::format::*;
use crate::num::*;
use crate::numeric;
use crate::parse::{self, CalcErr};
use crate::store;
use crate::tables::*;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Fiziksel tuşlar
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Shift,
    Alpha,
    Up,
    Down,
    Left,
    Right,
    Menu,
    On,
    Optn,
    Calc,
    Integ,
    X,
    Frac,
    Sqrt,
    Sq,
    Pow,
    Log,
    Ln,
    Neg,
    Dms,
    Inv,
    Sin,
    Cos,
    Tan,
    Sto,
    Eng,
    LPar,
    RPar,
    SD,
    MPlus,
    D(u8),
    Del,
    Ac,
    Mul,
    Div,
    Add,
    Sub,
    Dot,
    Exp,
    Ans,
    Eq,
}

impl Key {
    /// Testlerde kullanılan kısa tuş adları
        pub fn parse(s: &str) -> Option<Key> {
        Some(match s {
            "S" => Key::Shift,
            "A" => Key::Alpha,
            "up" => Key::Up,
            "down" => Key::Down,
            "<" => Key::Left,
            ">" => Key::Right,
            "menu" => Key::Menu,
            "on" => Key::On,
            "optn" => Key::Optn,
            "calc" => Key::Calc,
            "int" => Key::Integ,
            "x" => Key::X,
            "frac" => Key::Frac,
            "sqrt" => Key::Sqrt,
            "sq" => Key::Sq,
            "pow" => Key::Pow,
            "log" => Key::Log,
            "ln" => Key::Ln,
            "neg" => Key::Neg,
            "dms" => Key::Dms,
            "inv" => Key::Inv,
            "sin" => Key::Sin,
            "cos" => Key::Cos,
            "tan" => Key::Tan,
            "sto" => Key::Sto,
            "eng" => Key::Eng,
            "(" => Key::LPar,
            ")" => Key::RPar,
            "sd" => Key::SD,
            "m+" => Key::MPlus,
            "del" => Key::Del,
            "ac" => Key::Ac,
            "*" => Key::Mul,
            "/" => Key::Div,
            "+" => Key::Add,
            "-" => Key::Sub,
            "." => Key::Dot,
            "exp" => Key::Exp,
            "ans" => Key::Ans,
            "=" => Key::Eq,
            _ => Key::D(s.parse::<u8>().ok().filter(|d| *d < 10)?),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Ins(Tok),
    Tpl(Tpl),
    Up,
    Down,
    Left,
    Right,
    Equals,
    Approx,
    Del,
    Undo,
    InsMode,
    Clear,
    Off,
    Calc,
    Solve,
    Sto,
    Recall,
    MAdd,
    MSub,
    SD,
    MixedToggle,
    Eng,
    EngBack,
    Dms,
    Factor,
    Open(Menu),
    /// Menüde/listede satır seçimi (tıklama)
    Pick(usize),
    Base(u8),
    Qr,
    Nop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Mode,
    Setup,
    InOut,
    Angle,
    Format,
    Fix,
    Sci,
    Norm,
    EngSym,
    Fraction,
    Complex,
    Decimal,
    Recurring,
    Optn,
    Hyp,
    AngleUnit,
    EngPrefix,
    ConstCat,
    Const(u8),
    ConvCat,
    Conv(u8),
    Reset,
    ResetAsk(u8),
}

#[derive(Clone, Debug)]
enum Choice {
    Open(Menu),
    Ins(Tok),
    Set(Setup),
    Mode(Mode),
    Reset(u8),
    Cancel,
}

struct Item {
    key: Key,
    label: String,
    choice: Choice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Calculate,
    Complex,
    BaseN,
}

#[derive(Clone, Debug)]
struct Res {
    val: C,
    forms: Vec<Row>,
    idx: usize,
    /// ENG / ° ' " / FACT ile geçici gösterim
    special: Option<Row>,
    eng: Option<i32>,
    dms: bool,
    /// Pol/Rec ve SOLVE gibi çok satırlı sonuçlar
    lines: Vec<Row>,
    suffix: Option<String>,
    note: Option<&'static str>,
    approx: bool,
}

#[derive(Clone, Debug)]
struct Prompt {
    solve: bool,
    vars: Vec<Var>,
    i: usize,
    main: Row,
}

#[derive(Clone, Debug)]
enum St {
    Edit,
    Result(Box<Res>),
    Error(CalcErr),
    Msg(&'static str),
    Menu { m: Menu, page: usize, prev: Box<St> },
    Prompt(Prompt),
    /// SHIFT STO: bellek listesi
    Recall { prev: Box<St> },
}

pub struct Machine {
    pub ctx: Ctx,
    pub setup: Setup,
    pub mode: Mode,
    pub base: u8,
    ed: Editor,
    st: St,
    shift: bool,
    alpha: bool,
    sto: bool,
    ins: bool,
    /// ":" ile ayrılmış ifadelerde sıradaki parça
    seg: usize,
    /// "=" yeniden CALC/SOLVE soracak mı?
    again: Option<bool>,
    undo: Option<Editor>,
    hist: Vec<(Row, Res)>,
    hist_at: Option<usize>,
}

// ---------------------------------------------------------------- Ekran görüntüsü

#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub shift: bool,
    pub alpha: bool,
    pub busy: bool,
    /// Üst durum satırı: S, A, STO, M, D/R/G, FIX …
    pub status: Vec<&'static str>,
    /// Base-N ve Complex tuş renklendirmesi için
    pub mode: Option<Mode>,
    pub body: Body,
}

#[derive(Clone, Debug)]
pub enum Body {
    Calc {
        expr: Row,
        cursor: Option<Cursor>,
        suffix: Option<String>,
        result: Vec<Row>,
        note: Option<&'static str>,
    },
    Prompt { expr: Row, name: &'static str, value: Row, input: Row, cursor: Cursor },
    List { title: &'static str, items: Vec<String>, page: usize, pages: usize },
    Message { title: String, lines: Vec<String> },
}
impl Default for Body {
    fn default() -> Self {
        Body::Calc { expr: vec![], cursor: None, suffix: None, result: vec![], note: None }
    }
}

const PAGE: usize = 9;

fn err_name(k: ErrKind) -> &'static str {
    match k {
        ErrKind::Math => "Math ERROR",
        ErrKind::Syntax => "Syntax ERROR",
        ErrKind::Argument => "Argument ERROR",
        ErrKind::Variable => "Variable ERROR",
        ErrKind::CantSolve => "Can't Solve",
        ErrKind::TimeOut => "Time Out",
        ErrKind::Cancelled => "Cancelled",
    }
}

fn var_key(k: Key) -> Option<Var> {
    Some(match k {
        Key::Neg => Var::A,
        Key::Dms => Var::B,
        Key::Inv => Var::C,
        Key::Sin => Var::D,
        Key::Cos => Var::E,
        Key::Tan => Var::F,
        Key::MPlus => Var::M,
        Key::RPar | Key::X => Var::X,
        Key::SD => Var::Y,
        _ => return None,
    })
}

impl Machine {
    pub fn new(cancel: Arc<AtomicBool>) -> Self {
        let mut m = Machine {
            ctx: Ctx::new(cancel),
            setup: Setup::default(),
            mode: Mode::Calculate,
            base: 10,
            ed: Editor::default(),
            st: St::Edit,
            shift: false,
            alpha: false,
            sto: false,
            ins: false,
            seg: 0,
            again: None,
            undo: None,
            hist: vec![],
            hist_at: None,
        };
        m.apply_setup();
        m
    }

    fn apply_setup(&mut self) {
        self.ctx.angle = self.setup.angle;
        self.ctx.fmt = self.setup.fmt;
        self.ctx.complex = self.mode == Mode::Complex;
    }

    // ------------------------------------------------------------ Tuşlar

    /// true: pencere kapatılsın (OFF)
    pub fn press(&mut self, k: Key) -> bool {
        match k {
            Key::Shift => {
                self.shift = !self.shift;
                self.alpha = false;
                return false;
            }
            Key::Alpha => {
                self.alpha = !self.alpha;
                self.shift = false;
                return false;
            }
            _ => {}
        }
        let (shift, alpha) = (self.shift, self.alpha);
        self.shift = false;
        self.alpha = false;

        if self.sto {
            self.sto = false;
            if let Some(v) = var_key(k) {
                self.store(v);
                return false;
            }
        }
        if let St::Recall { prev } = &self.st
            && let Some(v) = var_key(k)
        {
            self.st = (**prev).clone();
            self.act(Act::Ins(Tok::Var(v)));
            return false;
        }
        if let St::Menu { m, page, .. } = &self.st
            && !shift
        {
            let (m, page) = (*m, *page);
            if let Some(i) = self.page_items(m, page).iter().position(|it| it.key == k) {
                self.act(Act::Pick(i));
                return false;
            }
            if m == Menu::ResetAsk(0) || matches!(m, Menu::ResetAsk(_)) {
                if k == Key::Eq {
                    self.act(Act::Pick(0));
                } else if k == Key::Ac {
                    self.act(Act::Clear);
                }
                return false;
            }
        }
        self.act(self.resolve(k, shift, alpha))
    }

    /// SHIFT/ALPHA ve moda göre tuşun anlamı
    fn resolve(&self, k: Key, shift: bool, alpha: bool) -> Act {
        use Act::*;
        let f = |f| Ins(Tok::Fun(f));
        if alpha {
            if let Some(v) = var_key(k).filter(|_| k != Key::X) {
                return Ins(Tok::Var(v));
            }
            return match k {
                Key::Calc => Ins(Tok::Eq),
                Key::Integ => Ins(Tok::Colon),
                Key::Eng => Ins(Tok::I),
                Key::Del => Undo,
                Key::Dot => f(Fun::RanInt),
                Key::Exp => Ins(Tok::E),
                _ => self.resolve(k, false, false),
            };
        }
        if self.mode == Mode::BaseN && !shift {
            match k {
                Key::Sq => return Base(10),
                Key::Pow => return Base(16),
                Key::Log => return Base(2),
                Key::Ln => return Base(8),
                // DEC/BIN/OCT'ta A–F yok; (−) işaret olarak kalır
                Key::Neg if self.base != 16 => return Ins(Tok::Neg),
                Key::Dms | Key::Inv | Key::Sin | Key::Cos | Key::Tan if self.base != 16 => {
                    return Nop;
                }
                Key::Neg | Key::Dms | Key::Inv | Key::Sin | Key::Cos | Key::Tan => {
                    return Ins(Tok::Digit(10 + var_key(k).unwrap() as u8));
                }
                _ => {}
            }
        }
        if self.mode == Mode::Complex && k == Key::Eng {
            return Ins(if shift { Tok::Ang } else { Tok::I });
        }
        if shift {
            return match k {
                Key::Menu => Open(Menu::Setup),
                Key::On => Clear,
                Key::Optn => Qr,
                Key::Calc => Solve,
                Key::Integ => Tpl(crate::expr::Tpl::Diff),
                Key::X => Tpl(crate::expr::Tpl::Sum),
                Key::Frac => Tpl(crate::expr::Tpl::Mixed),
                Key::Sqrt => Tpl(crate::expr::Tpl::Cbrt),
                Key::Sq => Ins(Tok::Cube),
                Key::Pow => Tpl(crate::expr::Tpl::Root),
                Key::Log => Tpl(crate::expr::Tpl::Exp10),
                Key::Ln => Tpl(crate::expr::Tpl::ExpE),
                Key::Neg => f(Fun::Log),
                Key::Dms => Factor,
                Key::Inv => Ins(Tok::Fact),
                Key::Sin => f(Fun::Asin),
                Key::Cos => f(Fun::Acos),
                Key::Tan => f(Fun::Atan),
                Key::Sto => Recall,
                Key::Eng => EngBack,
                Key::LPar => Tpl(crate::expr::Tpl::Abs),
                Key::RPar => Ins(Tok::Comma),
                Key::SD => MixedToggle,
                Key::MPlus => MSub,
                Key::D(7) => Open(Menu::ConstCat),
                Key::D(8) => Open(Menu::ConvCat),
                Key::D(9) => Open(Menu::Reset),
                Key::D(0) => f(Fun::Rnd),
                Key::Del => InsMode,
                Key::Ac => Off,
                Key::Mul => Ins(Tok::Npr),
                Key::Div => Ins(Tok::Ncr),
                Key::Add => f(Fun::Pol),
                Key::Sub => f(Fun::Rec),
                Key::Dot => Ins(Tok::Ran),
                Key::Exp => Ins(Tok::Pi),
                Key::Ans => Ins(Tok::Pct),
                Key::Eq => Approx,
                _ => self.resolve(k, false, false),
            };
        }
        match k {
            Key::Up => Up,
            Key::Down => Down,
            Key::Left => Left,
            Key::Right => Right,
            Key::Menu => Open(Menu::Mode),
            Key::On | Key::Ac => Clear,
            Key::Optn => Open(Menu::Optn),
            Key::Calc => Calc,
            Key::Integ => Tpl(crate::expr::Tpl::Int),
            Key::X => Ins(Tok::Var(Var::X)),
            Key::Frac => Tpl(crate::expr::Tpl::Frac),
            Key::Sqrt => Tpl(crate::expr::Tpl::Sqrt),
            Key::Sq => Ins(Tok::Sq),
            Key::Pow => Tpl(crate::expr::Tpl::Pow),
            Key::Log => Tpl(crate::expr::Tpl::LogB),
            Key::Ln => f(Fun::Ln),
            Key::Neg => Ins(Tok::Neg),
            Key::Dms => Dms,
            Key::Inv => Ins(Tok::Inv),
            Key::Sin => f(Fun::Sin),
            Key::Cos => f(Fun::Cos),
            Key::Tan => f(Fun::Tan),
            Key::Sto => Sto,
            Key::Eng => Eng,
            Key::LPar => Ins(Tok::LParen),
            Key::RPar => Ins(Tok::RParen),
            Key::SD => SD,
            Key::MPlus => MAdd,
            Key::D(d) => Ins(Tok::Digit(d)),
            Key::Del => Del,
            Key::Mul => Ins(Tok::Mul),
            Key::Div => Ins(Tok::Div),
            Key::Add => Ins(Tok::Add),
            Key::Sub => Ins(Tok::Sub),
            Key::Dot => Ins(Tok::Dot),
            Key::Exp => Tpl(crate::expr::Tpl::Sci),
            Key::Ans => Ins(Tok::Ans),
            Key::Eq => Equals,
            Key::Shift | Key::Alpha => Nop,
        }
    }

    /// Klavyeden yazılan karakter
    pub fn type_char(&mut self, ch: char) -> bool {
        let shift = std::mem::take(&mut self.shift);
        let alpha = std::mem::take(&mut self.alpha);
        if let Some(d) = ch.to_digit(10) {
            // Menüdeyken ve SHIFT/ALPHA'dan sonra rakamlar tuş gibi davranır.
            (self.shift, self.alpha) = (shift, alpha);
            return self.press(Key::D(d as u8));
        }
        if self.mode == Mode::BaseN && self.base == 16 && ch.is_ascii_hexdigit() {
            let d = ch.to_digit(16).unwrap() as u8;
            return self.act(Act::Ins(Tok::Digit(d)));
        }
        let f = |f| Act::Ins(Tok::Fun(f));
        let a = match ch {
            '+' => Act::Ins(Tok::Add),
            '-' | '−' => Act::Ins(Tok::Sub),
            '*' | '×' | '·' => Act::Ins(Tok::Mul),
            '/' | '÷' => Act::Ins(Tok::Div),
            '(' => Act::Ins(Tok::LParen),
            ')' => Act::Ins(Tok::RParen),
            '.' => Act::Ins(Tok::Dot),
            ',' => Act::Ins(if self.wants_comma() { Tok::Comma } else { Tok::Dot }),
            ';' => Act::Ins(Tok::Comma),
            ':' => Act::Ins(Tok::Colon),
            '=' | '\r' | '\n' => Act::Equals,
            '^' => Act::Tpl(Tpl::Pow),
            '!' => Act::Ins(Tok::Fact),
            '%' => Act::Ins(Tok::Pct),
            '°' | '\'' | '"' => Act::Ins(Tok::Dms),
            '²' => Act::Ins(Tok::Sq),
            '³' => Act::Ins(Tok::Cube),
            '√' | 'r' => Act::Tpl(Tpl::Sqrt),
            'π' | 'p' => Act::Ins(Tok::Pi),
            'e' => Act::Ins(Tok::E),
            'i' => Act::Ins(Tok::I),
            's' => f(Fun::Sin),
            'c' => f(Fun::Cos),
            't' => f(Fun::Tan),
            'l' => f(Fun::Ln),
            'g' => f(Fun::Log),
            'a' => Act::Ins(Tok::Ans),
            'x' => Act::Ins(Tok::Var(Var::X)),
            'y' => Act::Ins(Tok::Var(Var::Y)),
            'A'..='F' => Act::Ins(Tok::Var(VARS[ch as usize - 'A' as usize])),
            'M' => Act::Ins(Tok::Var(Var::M)),
            _ => return false,
        };
        self.act(a)
    }
    /// İmleç iki argümanlı bir fonksiyonun içindeyse "," ayırıcıdır, değilse ondalık virgül.
    fn wants_comma(&self) -> bool {
        let r = row_at(&self.ed.row, &self.ed.cur.path);
        let mut open = vec![];
        for n in &r[..self.ed.cur.pos] {
            match n {
                Node::T(Tok::LParen) => open.push(None),
                Node::T(Tok::Fun(f)) => open.push(Some(*f)),
                Node::T(Tok::RParen) => {
                    open.pop();
                }
                _ => {}
            }
        }
        matches!(open.last(), Some(Some(Fun::Pol | Fun::Rec | Fun::RanInt)))
    }

    // ------------------------------------------------------------ Eylemler

    pub fn act(&mut self, a: Act) -> bool {
        match self.st.clone() {
            St::Menu { m, page, prev } => return self.act_menu(a, m, page, prev),
            St::Recall { prev } => {
                if let Act::Pick(i) = a {
                    if let Some(v) = VARS.get(i) {
                        self.st = *prev;
                        return self.act(Act::Ins(Tok::Var(*v)));
                    }
                } else if matches!(a, Act::Clear | Act::Del | Act::Left | Act::Off) {
                    self.st = *prev;
                    return a == Act::Off;
                }
                return false;
            }
            St::Error(e) => {
                match a {
                    Act::Left | Act::Right => {
                        self.st = St::Edit;
                        self.again = None;
                        if let Some(c) = e.at {
                            self.ed.cur = c;
                        }
                    }
                    Act::Clear => {
                        self.st = St::Edit;
                        self.clear();
                    }
                    Act::Off => return true,
                    _ => {}
                }
                return false;
            }
            St::Msg(_) => {
                self.st = St::Edit;
                return a == Act::Off;
            }
            _ => {}
        }
        match a {
            Act::Nop | Act::Pick(_) => {}
            Act::Off => return true,
            Act::Ins(t) => self.insert(t),
            Act::Tpl(t) => self.insert_tpl(t),
            Act::Clear => self.clear(),
            Act::Del => {
                if self.in_result() {
                    self.edit_result(true);
                }
                self.undo = Some(self.ed.clone());
                self.ed.delete();
            }
            Act::Undo => {
                if let Some(u) = self.undo.take() {
                    if self.in_result() {
                        self.st = St::Edit;
                    }
                    self.undo = Some(std::mem::replace(&mut self.ed, u));
                }
            }
            Act::InsMode => self.ins = !self.ins,
            Act::Left | Act::Right => self.horizontal(a == Act::Right),
            Act::Up | Act::Down => self.vertical(a == Act::Up),
            Act::Equals => self.equals(false),
            Act::Approx => self.equals(true),
            Act::Calc => self.start_prompt(false),
            Act::Solve => self.start_prompt(true),
            Act::Sto => {
                if !matches!(self.st, St::Prompt(_)) {
                    self.sto = true;
                }
            }
            Act::Recall => self.st = St::Recall { prev: Box::new(self.st.clone()) },
            Act::MAdd | Act::MSub => self.memory(a == Act::MSub),
            Act::SD => self.with_res(|_, r| {
                if r.special.take().is_some() {
                    r.eng = None;
                    r.dms = false;
                } else {
                    r.idx = (r.idx + 1) % r.forms.len();
                }
            }),
            Act::MixedToggle => self.with_res(|s, r| {
                // Kesir biçimini bileşik ↔ tam sayılı çevirir
                let now = &r.forms[r.idx];
                let alt = [true, false]
                    .into_iter()
                    .filter_map(|m| s.exact(&r.val.re, m))
                    .find(|f| f != now && r.special.as_ref() != Some(f));
                if let (true, Some(f)) = (r.val.is_real(), alt) {
                    if let Some(i) = r.forms.iter().position(|x| Some(x) == s.exact(&r.val.re, false).as_ref()
                        || Some(x) == s.exact(&r.val.re, true).as_ref())
                    {
                        r.forms[i] = f;
                        r.idx = i;
                        r.special = None;
                    }
                }
            }),
            Act::Eng | Act::EngBack => {
                let back = a == Act::EngBack;
                self.with_res(|s, r| {
                    if !r.val.is_real() {
                        return;
                    }
                    let x = &r.val.re;
                    let e = match r.eng {
                        Some(e) if back => e + 3,
                        Some(e) => e - 3,
                        None => Setup::eng_start(x) + if back { 3 } else { 0 },
                    };
                    if let Some(row) = s.eng(x, e) {
                        r.special = Some(row);
                        r.eng = Some(e);
                        r.dms = false;
                    }
                });
            }
            Act::Dms => {
                if self.in_result() {
                    self.with_res(|s, r| {
                        r.eng = None;
                        r.dms = !r.dms;
                        r.special = if r.dms && r.val.is_real() { s.dms(&r.val.re) } else { None };
                    });
                } else {
                    self.insert(Tok::Dms);
                }
            }
            Act::Factor => self.with_res(|_, r| {
                if r.val.is_real()
                    && let Some(f) = factorize(&r.val.re)
                {
                    r.special = Some(f);
                    r.eng = None;
                    r.dms = false;
                }
            }),
            Act::Open(m) => {
                if self.mode == Mode::BaseN && matches!(m, Menu::ConstCat | Menu::ConvCat) {
                    return false;
                }
                self.st = St::Menu { m, page: 0, prev: Box::new(self.st.clone()) };
            }
            Act::Base(b) => {
                self.base = b;
                let base = self.base;
                self.with_res(|_, r| {
                    if let Some(v) = r.val.re.as_i64() {
                        r.forms = vec![vec![Node::Txt(basen::format(v as i32, base))]];
                    }
                });
            }
            Act::Qr => self.st = St::Msg("QR Code"),
        }
        false
    }

    fn in_result(&self) -> bool {
        matches!(self.st, St::Result(_))
    }
    fn with_res(&mut self, f: impl FnOnce(&Setup, &mut Res)) {
        if let St::Result(r) = &mut self.st
            && r.lines.is_empty()
        {
            f(&self.setup, r);
        }
    }
    /// Sonuç ekranından ifadeyi düzenlemeye dön
    fn edit_result(&mut self, end: bool) {
        self.st = St::Edit;
        self.again = None;
        self.hist_at = None;
        let row = std::mem::take(&mut self.ed.row);
        self.ed = if end { Editor::at_end(row) } else { Editor::at_start(row) };
    }
    fn clear(&mut self) {
        if let St::Prompt(p) = &self.st {
            // Girdi doluysa onu sil, boşsa CALC/SOLVE'dan çık
            if self.ed.is_empty() {
                self.ed = Editor::at_end(p.main.clone());
                self.st = St::Edit;
            } else {
                self.ed = Editor::default();
            }
            return;
        }
        if !self.ed.is_empty() {
            self.undo = Some(std::mem::take(&mut self.ed));
        }
        self.st = St::Edit;
        self.again = None;
        self.hist_at = None;
        self.ins = false;
        self.sto = false;
        self.seg = 0;
    }

    fn allowed(&self, t: Tok) -> bool {
        match self.mode {
            Mode::BaseN => matches!(
                t,
                Tok::Digit(_)
                    | Tok::Add
                    | Tok::Sub
                    | Tok::Mul
                    | Tok::Div
                    | Tok::Neg
                    | Tok::LParen
                    | Tok::RParen
                    | Tok::Var(_)
                    | Tok::Ans
                    | Tok::And
                    | Tok::Or
                    | Tok::Xor
                    | Tok::Xnor
                    | Tok::Base(_)
                    | Tok::Colon
                    | Tok::Fun(Fun::Neg | Fun::Not)
            ),
            Mode::Complex => true,
            Mode::Calculate => !matches!(t, Tok::I | Tok::Ang),
        }
    }

    /// Sonuç ekranındayken yeni tuş: işleçse Ans'tan devam, değilse temiz başlangıç
    fn continue_from_result(&mut self, needs_operand: bool) {
        if self.in_result() {
            self.st = St::Edit;
            self.again = None;
            self.hist_at = None;
            self.seg = 0;
            self.ed = Editor::default();
            if needs_operand {
                self.ed.insert(Node::T(Tok::Ans));
            }
        }
    }
    fn insert(&mut self, t: Tok) {
        if !self.allowed(t) {
            return;
        }
        let op = matches!(
            t,
            Tok::Add
                | Tok::Sub
                | Tok::Mul
                | Tok::Div
                | Tok::Sq
                | Tok::Cube
                | Tok::Inv
                | Tok::Fact
                | Tok::Pct
                | Tok::Npr
                | Tok::Ncr
                | Tok::Ang
                | Tok::Eng(_)
                | Tok::Conv(_)
                | Tok::UDeg
                | Tok::URad
                | Tok::UGra
                | Tok::And
                | Tok::Or
                | Tok::Xor
                | Tok::Xnor
                | Tok::ToPolar
                | Tok::ToRect
        );
        self.continue_from_result(op);
        self.ed.insert(Node::T(t));
    }
    fn insert_tpl(&mut self, t: Tpl) {
        if self.mode == Mode::BaseN
            || (self.mode == Mode::Complex && matches!(t, Tpl::Int | Tpl::Diff | Tpl::Sum))
        {
            return;
        }
        self.continue_from_result(matches!(t, Tpl::Pow | Tpl::Sci));
        let wrap = std::mem::take(&mut self.ins) && !matches!(t, Tpl::Pow | Tpl::Sci);
        self.ed.insert_tpl(t, wrap);
    }

    fn horizontal(&mut self, right: bool) {
        if self.in_result() {
            return self.edit_result(!right);
        }
        if self.ed.is_empty() && matches!(self.st, St::Edit) {
            // AC'den sonra ◄ ► son ifadeyi geri getirir
            if let Some((row, _)) = self.hist.last() {
                let row = row.clone();
                self.ed = if right { Editor::at_start(row) } else { Editor::at_end(row) };
            }
            return;
        }
        let moved = if right { self.ed.right() } else { self.ed.left() };
        if !moved && !self.ed.is_empty() {
            self.ed.cur =
                Cursor { path: vec![], pos: if right { 0 } else { self.ed.row.len() } };
        }
    }
    fn vertical(&mut self, up: bool) {
        match &mut self.st {
            St::Prompt(p) if self.ed.is_empty() => {
                let n = p.vars.len();
                p.i = if up { p.i.saturating_sub(1) } else { (p.i + 1).min(n - 1) };
            }
            St::Edit if !self.ed.is_empty() => {
                self.ed.vertical(up);
            }
            St::Edit | St::Result(_) if !self.hist.is_empty() => {
                let n = self.hist.len();
                let at = match (self.hist_at, up) {
                    (Some(i), true) => i.saturating_sub(1),
                    (Some(i), false) => (i + 1).min(n - 1),
                    (None, true) if self.in_result() => n.saturating_sub(2),
                    (None, _) => n - 1,
                };
                let (row, res) = self.hist[at].clone();
                self.hist_at = Some(at);
                self.ed = Editor::at_end(row);
                self.st = St::Result(Box::new(res));
                self.again = None;
                self.seg = 0;
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ Hesaplama

    fn fail(&mut self, e: CalcErr) {
        self.st = if e.kind == ErrKind::Cancelled { St::Edit } else { St::Error(e) };
    }
    fn segments(row: &Row) -> Vec<(usize, usize)> {
        let mut v = vec![];
        let mut a = 0;
        for (i, n) in row.iter().enumerate() {
            if *n == Node::T(Tok::Colon) {
                v.push((a, i));
                a = i + 1;
            }
        }
        v.push((a, row.len()));
        v
    }

    fn evaluate(&mut self, row: &Row, (a, mut b): (usize, usize)) -> Result<(C, Option<bool>), CalcErr> {
        self.ctx.begin();
        self.apply_setup();
        if self.mode == Mode::BaseN {
            let r = basen::eval(&row[a..b], self.base, &self.ctx.vars, &self.ctx.ans);
            return match r {
                Ok(v) => Ok((C::int(v as i64), None)),
                Err(mut e) => {
                    if let Some(c) = &mut e.at {
                        c.pos += a;
                    }
                    Err(e)
                }
            };
        }
        let mut polar = None;
        while b > a
            && let Node::T(t @ (Tok::ToPolar | Tok::ToRect)) = row[b - 1]
        {
            polar.get_or_insert(t == Tok::ToPolar);
            b -= 1;
        }
        let p = parse::parse(row, a, b)?;
        Ok((self.ctx.run(&p)?, polar))
    }

    fn make_res(&self, val: C, approx: bool) -> Res {
        let forms = if self.mode == Mode::BaseN {
            let v = val.re.as_i64().unwrap_or(0) as i32;
            vec![vec![Node::Txt(basen::format(v, self.base))]]
        } else {
            self.setup.forms(&val, approx)
        };
        Res {
            val,
            forms,
            idx: 0,
            special: None,
            eng: None,
            dms: false,
            lines: vec![],
            suffix: None,
            note: None,
            approx,
        }
    }

    fn labeled(&self, label: &str, x: &Num) -> Row {
        let mut r = vec![Node::Txt(label.into())];
        r.extend(self.setup.forms(&x.clone().into(), false).swap_remove(0));
        r
    }

    /// Sıradaki parçayı hesaplar ve sonuç ekranına geçer.
    fn compute(&mut self, approx: bool) -> bool {
        let row = self.ed.row.clone();
        let segs = Self::segments(&row);
        let seg = segs[self.seg.min(segs.len() - 1)];
        // Sabit ve birim dönüşümü içeren işlemlerde 127/5 yerine 25.4 göster
        let approx = approx
            || row[seg.0..seg.1].iter().any(|n| matches!(n, Node::T(Tok::Conv(_) | Tok::Const(_))));
        match self.evaluate(&row, seg) {
            Ok((v, polar)) => {
                self.ctx.ans = v.clone();
                let keep = self.setup.polar;
                self.setup.polar = polar.unwrap_or(keep);
                let mut r = self.make_res(v, approx);
                self.setup.polar = keep;
                let part = &row[seg.0..seg.1];
                if let Some(y) = self.ctx.second.take()
                    && let Some(Node::T(Tok::Fun(f @ (Fun::Pol | Fun::Rec)))) = part.first()
                    && whole_call(part)
                {
                    let (a, b) = if *f == Fun::Pol { ("r=", "θ=") } else { ("x=", "y=") };
                    r.lines = vec![self.labeled(a, &r.val.re), self.labeled(b, &y)];
                }
                if is_sexagesimal(part) && r.val.is_real() {
                    r.special = self.setup.dms(&r.val.re);
                    r.dms = r.special.is_some();
                }
                if self.seg + 1 < segs.len() {
                    r.note = Some("Disp");
                }
                if self.hist.len() >= 50 {
                    self.hist.remove(0);
                }
                self.hist.push((row, r.clone()));
                self.hist_at = None;
                self.st = St::Result(Box::new(r));
                true
            }
            Err(e) => {
                self.fail(e);
                false
            }
        }
    }

    fn equals(&mut self, approx: bool) {
        if let St::Prompt(_) = self.st {
            return self.prompt_enter();
        }
        if self.ed.is_empty() {
            return;
        }
        if self.in_result() {
            let more = self.seg + 1 < Self::segments(&self.ed.row).len();
            if more && self.hist_at.is_none() {
                self.seg += 1;
                self.compute(approx);
                return;
            }
            if let Some(solve) = self.again {
                return self.start_prompt(solve);
            }
        }
        self.seg = 0;
        self.compute(approx);
    }

    fn store(&mut self, v: Var) {
        if let Some(val) = self.value_now() {
            self.ctx.vars[v as usize] = val;
            if let St::Result(r) = &mut self.st {
                r.suffix = Some(format!("→{}", v.name()));
            }
        }
    }
    /// Ekrandaki sonuç; düzenleme sürüyorsa önce hesaplanır.
    fn value_now(&mut self) -> Option<C> {
        match &self.st {
            St::Result(r) => return Some(r.val.clone()),
            St::Edit => {}
            _ => return None,
        }
        if self.ed.is_empty() {
            self.ed.insert(Node::T(Tok::Ans));
        }
        self.seg = 0;
        self.compute(false).then(|| self.ctx.ans.clone())
    }
    fn memory(&mut self, minus: bool) {
        if let Some(v) = self.value_now() {
            let m = &self.ctx.vars[Var::M as usize];
            match if minus { m.sub(&v) } else { m.add(&v) } {
                Ok(n) => {
                    self.ctx.vars[Var::M as usize] = n;
                    if let St::Result(r) = &mut self.st {
                        r.suffix = Some(if minus { "M−" } else { "M+" }.into());
                    }
                }
                Err(k) => self.fail(k.into()),
            }
        }
    }

    // ------------------------------------------------------------ CALC / SOLVE

    fn start_prompt(&mut self, solve: bool) {
        if matches!(self.st, St::Prompt(_))
            || self.ed.is_empty()
            || self.mode == Mode::BaseN
            || (solve && self.mode != Mode::Calculate)
        {
            return;
        }
        let vars = vars_in(&self.ed.row);
        if solve && !vars.contains(&Var::X) {
            return self.fail(ErrKind::Variable.into());
        }
        self.seg = 0;
        if vars.is_empty() {
            self.compute(false);
            return;
        }
        let main = std::mem::take(&mut self.ed).row;
        self.again = Some(solve);
        self.st = St::Prompt(Prompt { solve, vars, i: 0, main });
    }

    fn prompt_enter(&mut self) {
        let St::Prompt(mut p) = self.st.clone() else { return };
        if !self.ed.is_empty() {
            let row = self.ed.row.clone();
            match self.evaluate(&row, (0, row.len())) {
                Ok((v, _)) => self.ctx.vars[p.vars[p.i] as usize] = v,
                Err(e) => {
                    self.ed = Editor::at_end(p.main);
                    return self.fail(CalcErr { at: None, ..e });
                }
            }
            self.ed = Editor::default();
        }
        if p.i + 1 < p.vars.len() {
            p.i += 1;
            self.st = St::Prompt(p);
            return;
        }
        self.ed = Editor::at_end(p.main.clone());
        self.st = St::Edit;
        if p.solve {
            self.solve();
        } else {
            self.compute(false);
        }
    }

    fn solve(&mut self) {
        let row = self.ed.row.clone();
        self.ctx.begin();
        self.apply_setup();
        let eq = row.iter().position(|n| *n == Node::T(Tok::Eq));
        let mut run = || -> Result<(Num, Num), CalcErr> {
            let l = parse::parse(&row, 0, eq.unwrap_or(row.len()))?;
            let r = match eq {
                Some(e) => Some(parse::parse(&row, e + 1, row.len())?),
                None => None,
            };
            let guess = self.ctx.vars[Var::X as usize].real()?.clone();
            Ok(numeric::solve(&mut self.ctx, &l.ast, r.as_ref().map(|r| &r.ast), &guess)?)
        };
        match run() {
            Ok((x, d)) => {
                self.ctx.vars[Var::X as usize] = x.clone().into();
                self.ctx.ans = x.clone().into();
                let mut r = self.make_res(x.clone().into(), false);
                let mut dx = vec![Node::Txt("x=".into())];
                dx.extend(self.setup.decimal(&x));
                let mut dl = vec![Node::Txt("L−R=".into())];
                dl.extend(self.setup.decimal(&d));
                r.lines = vec![dx, dl];
                self.hist.push((row, r.clone()));
                self.hist_at = None;
                self.st = St::Result(Box::new(r));
            }
            Err(e) => self.fail(e),
        }
    }

    // ------------------------------------------------------------ Menüler

    fn items(&self, m: Menu) -> (&'static str, Vec<Item>) {
        let s = &self.setup;
        let mut v: Vec<(String, Choice)> = vec![];
        let mark = |on: bool, t: &str| if on { format!("{t} ✓") } else { t.to_string() };
        let mut set = |label: &str, f: &dyn Fn(&mut Setup)| {
            let mut n = s.clone();
            f(&mut n);
            v.push((mark(n == *s, label), Choice::Set(n)));
        };
        let title = match m {
            Menu::Mode => {
                for (t, k) in [
                    ("Calculate", Mode::Calculate),
                    ("Complex", Mode::Complex),
                    ("Base-N", Mode::BaseN),
                ] {
                    v.push((mark(self.mode == k, t), Choice::Mode(k)));
                }
                "MENU"
            }
            Menu::Setup => {
                for (t, k) in [
                    ("Input/Output", Menu::InOut),
                    ("Angle Unit", Menu::Angle),
                    ("Number Format", Menu::Format),
                    ("Engineer Symbol", Menu::EngSym),
                    ("Fraction Result", Menu::Fraction),
                    ("Complex", Menu::Complex),
                    ("Decimal Mark", Menu::Decimal),
                    ("Recurring Dec", Menu::Recurring),
                ] {
                    v.push((t.into(), Choice::Open(k)));
                }
                "SETUP"
            }
            Menu::InOut => {
                set("MathI/MathO", &|s| s.exact_out = true);
                set("MathI/DecimalO", &|s| s.exact_out = false);
                "Input/Output"
            }
            Menu::Angle => {
                set("Degree", &|s| s.angle = Angle::Deg);
                set("Radian", &|s| s.angle = Angle::Rad);
                set("Gradian", &|s| s.angle = Angle::Gra);
                "Angle Unit"
            }
            Menu::Format => {
                for (t, k, on) in [
                    ("Fix", Menu::Fix, matches!(s.fmt, NumFmt::Fix(_))),
                    ("Sci", Menu::Sci, matches!(s.fmt, NumFmt::Sci(_))),
                    ("Norm", Menu::Norm, matches!(s.fmt, NumFmt::Norm(_))),
                ] {
                    v.push((mark(on, t), Choice::Open(k)));
                }
                "Number Format"
            }
            Menu::Fix | Menu::Sci => {
                let fix = m == Menu::Fix;
                let items = (0..10u8)
                    .map(|n| {
                        let f = if fix {
                            NumFmt::Fix(n)
                        } else {
                            NumFmt::Sci(if n == 0 { 10 } else { n })
                        };
                        let shown = if !fix && n == 0 { 10 } else { n };
                        let label = format!("{n}: {} {shown}", if fix { "Fix" } else { "Sci" });
                        Item {
                            key: Key::D(n),
                            label: mark(s.fmt == f, &label),
                            choice: Choice::Set(Setup { fmt: f, ..s.clone() }),
                        }
                    })
                    .collect();
                return (if fix { "Fix 0~9" } else { "Sci 0~9" }, items);
            }
            Menu::Norm => {
                set("Norm 1", &|s| s.fmt = NumFmt::Norm(1));
                set("Norm 2", &|s| s.fmt = NumFmt::Norm(2));
                "Norm 1~2"
            }
            Menu::EngSym => {
                set("On", &|s| s.eng_symbol = true);
                set("Off", &|s| s.eng_symbol = false);
                "Engineer Symbol"
            }
            Menu::Fraction => {
                set("ab/c", &|s| s.mixed = true);
                set("d/c", &|s| s.mixed = false);
                "Fraction Result"
            }
            Menu::Complex => {
                set("a+bi", &|s| s.polar = false);
                set("r∠θ", &|s| s.polar = true);
                "Complex Result"
            }
            Menu::Decimal => {
                set("Dot", &|s| s.comma = false);
                set("Comma", &|s| s.comma = true);
                "Decimal Mark"
            }
            Menu::Recurring => {
                set("On", &|s| s.recurring = true);
                set("Off", &|s| s.recurring = false);
                "Recurring Dec"
            }
            Menu::Optn => {
                let mut ins = |t: &str, k: Tok| v.push((t.into(), Choice::Ins(k)));
                if self.mode == Mode::BaseN {
                    ins("Neg(", Tok::Fun(Fun::Neg));
                    ins("Not(", Tok::Fun(Fun::Not));
                    ins("and", Tok::And);
                    ins("or", Tok::Or);
                    ins("xor", Tok::Xor);
                    ins("xnor", Tok::Xnor);
                    ins("d (DEC)", Tok::Base(10));
                    ins("h (HEX)", Tok::Base(16));
                    ins("b (BIN)", Tok::Base(2));
                    ins("o (OCT)", Tok::Base(8));
                } else {
                    if self.mode == Mode::Complex {
                        ins("Argument", Tok::Fun(Fun::Arg));
                        ins("Conjugate", Tok::Fun(Fun::Conjg));
                        ins("Real Part", Tok::Fun(Fun::ReP));
                        ins("Imaginary Part", Tok::Fun(Fun::ImP));
                        ins("▶r∠θ", Tok::ToPolar);
                        ins("▶a+bi", Tok::ToRect);
                    }
                    v.push(("Hyperbolic Func".into(), Choice::Open(Menu::Hyp)));
                    v.push(("Angle Unit".into(), Choice::Open(Menu::AngleUnit)));
                    v.push(("Engineer Symbol".into(), Choice::Open(Menu::EngPrefix)));
                }
                "OPTN"
            }
            Menu::Hyp => {
                for (t, f) in [
                    ("sinh", Fun::Sinh),
                    ("cosh", Fun::Cosh),
                    ("tanh", Fun::Tanh),
                    ("sinh⁻¹", Fun::Asinh),
                    ("cosh⁻¹", Fun::Acosh),
                    ("tanh⁻¹", Fun::Atanh),
                ] {
                    v.push((t.into(), Choice::Ins(Tok::Fun(f))));
                }
                "Hyperbolic Func"
            }
            Menu::AngleUnit => {
                for (t, k) in [("°", Tok::UDeg), ("r", Tok::URad), ("g", Tok::UGra)] {
                    v.push((t.into(), Choice::Ins(k)));
                }
                "Angle Unit"
            }
            Menu::EngPrefix => {
                for i in [4, 3, 2, 1, 0, 5, 6, 7, 8, 9, 10] {
                    let (e, t) = ENG_SYMS[i];
                    let sup: String = e
                        .to_string()
                        .chars()
                        .map(|c| match c {
                            '-' => '⁻',
                            c => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹']
                                [c as usize - '0' as usize],
                        })
                        .collect();
                    v.push((format!("{t}  (10{sup})"), Choice::Ins(Tok::Eng(e))));
                }
                "Engineer Symbol"
            }
            Menu::ConstCat => {
                for (i, (t, ..)) in CONST_CATS.iter().enumerate() {
                    v.push((t.to_string(), Choice::Open(Menu::Const(i as u8))));
                }
                "CONST"
            }
            Menu::Const(c) => {
                let (t, a, b) = CONST_CATS[c as usize];
                for (i, k) in CONSTS.iter().enumerate().take(b).skip(a) {
                    v.push((k.sym.into(), Choice::Ins(Tok::Const(i as u8))));
                }
                t
            }
            Menu::ConvCat => {
                for (i, (t, ..)) in CONV_CATS.iter().enumerate() {
                    v.push((t.to_string(), Choice::Open(Menu::Conv(i as u8))));
                }
                "CONV"
            }
            Menu::Conv(c) => {
                let (t, a, b) = CONV_CATS[c as usize];
                for (i, k) in CONVS.iter().enumerate().take(b).skip(a) {
                    v.push((format!("{}▶{}", k.from, k.to), Choice::Ins(Tok::Conv(i as u8))));
                }
                t
            }
            Menu::Reset => {
                for (i, t) in ["Setup Data", "Memory", "Initialize All"].iter().enumerate() {
                    v.push((t.to_string(), Choice::Open(Menu::ResetAsk(i as u8 + 1))));
                }
                "RESET"
            }
            Menu::ResetAsk(n) => {
                let items = vec![
                    Item { key: Key::Eq, label: "[=]  Yes".into(), choice: Choice::Reset(n) },
                    Item { key: Key::Ac, label: "[AC] Cancel".into(), choice: Choice::Cancel },
                ];
                let t = ["Reset Setup?", "Reset Memory?", "Initialize All?"][n as usize - 1];
                return (t, items);
            }
        };
        let items = v
            .into_iter()
            .enumerate()
            .map(|(i, (label, choice))| {
                let n = i % PAGE + 1;
                Item { key: Key::D(n as u8), label: format!("{n}: {label}"), choice }
            })
            .collect();
        (title, items)
    }
    fn page_size(m: Menu) -> usize {
        if matches!(m, Menu::Fix | Menu::Sci) { 10 } else { PAGE }
    }
    fn page_items(&self, m: Menu, page: usize) -> Vec<Item> {
        let n = Self::page_size(m);
        self.items(m).1.into_iter().skip(page * n).take(n).collect()
    }

    fn act_menu(&mut self, a: Act, m: Menu, page: usize, prev: Box<St>) -> bool {
        let pages = self.items(m).1.len().div_ceil(Self::page_size(m));
        match a {
            Act::Clear => self.st = *prev,
            Act::Off => {
                self.st = *prev;
                return true;
            }
            Act::Open(n) => self.st = St::Menu { m: n, page: 0, prev },
            Act::Down | Act::Right if page + 1 < pages => {
                self.st = St::Menu { m, page: page + 1, prev };
            }
            Act::Up | Act::Left if page > 0 => {
                self.st = St::Menu { m, page: page - 1, prev };
            }
            Act::Left | Act::Del => {
                // Üst menüye dön
                let up = match m {
                    Menu::InOut
                    | Menu::Angle
                    | Menu::Format
                    | Menu::EngSym
                    | Menu::Fraction
                    | Menu::Complex
                    | Menu::Decimal
                    | Menu::Recurring => Some(Menu::Setup),
                    Menu::Fix | Menu::Sci | Menu::Norm => Some(Menu::Format),
                    Menu::Hyp | Menu::AngleUnit | Menu::EngPrefix => Some(Menu::Optn),
                    Menu::Const(_) => Some(Menu::ConstCat),
                    Menu::Conv(_) => Some(Menu::ConvCat),
                    Menu::ResetAsk(_) => Some(Menu::Reset),
                    _ => None,
                };
                self.st = match up {
                    Some(m) => St::Menu { m, page: 0, prev },
                    None => *prev,
                };
            }
            Act::Pick(i) => {
                let Some(it) = self.page_items(m, page).into_iter().nth(i) else { return false };
                match it.choice {
                    Choice::Open(n) => self.st = St::Menu { m: n, page: 0, prev },
                    Choice::Ins(t) => {
                        self.st = *prev;
                        if matches!(self.st, St::Error(_) | St::Msg(_)) {
                            self.st = St::Edit;
                        }
                        self.insert(t);
                    }
                    Choice::Set(s) => {
                        self.setup = s;
                        self.apply_setup();
                        self.st = *prev;
                        self.refresh();
                    }
                    Choice::Mode(k) => self.set_mode(k),
                    Choice::Reset(n) => {
                        if n != 2 {
                            self.setup = Setup::default();
                        }
                        if n != 1 {
                            self.ctx.vars = std::array::from_fn(|_| C::zero());
                            self.ctx.ans = C::zero();
                        }
                        if n == 3 {
                            self.hist.clear();
                            self.undo = None;
                        }
                        self.set_mode(if n == 2 { self.mode } else { Mode::Calculate });
                    }
                    Choice::Cancel => self.st = *prev,
                }
            }
            _ => {}
        }
        false
    }
    fn set_mode(&mut self, m: Mode) {
        self.mode = m;
        self.base = 10;
        self.st = St::Edit;
        self.ed = Editor::default();
        self.hist.clear();
        self.undo = None;
        self.clear();
        self.apply_setup();
    }
    /// Ayar değişince ekrandaki sonucu yeniden biçimlendir
    fn refresh(&mut self) {
        if let St::Result(r) = &self.st
            && r.lines.is_empty()
        {
            let mut n = self.make_res(r.val.clone(), r.approx);
            n.suffix = r.suffix.clone();
            n.note = r.note;
            self.st = St::Result(Box::new(n));
        }
    }

    // ------------------------------------------------------------ Görüntü

    pub fn screen(&self) -> Screen {
        let s = &self.setup;
        let mut status = vec![];
        let mut on = |c: bool, t: &'static str| {
            if c {
                status.push(t)
            }
        };
        on(self.shift, "S");
        on(self.alpha, "A");
        on(self.sto, "STO");
        on(self.ins, "INS");
        on(!self.ctx.vars[Var::M as usize].is_zero(), "M");
        if self.mode == Mode::BaseN {
            let t = match self.base {
                10 => "DEC",
                16 => "HEX",
                2 => "BIN",
                _ => "OCT",
            };
            on(true, t);
        } else {
            on(self.mode == Mode::Complex, "i");
            on(self.mode == Mode::Complex && s.polar, "∠");
            on(true, ["DEG", "RAD", "GRA"][s.angle as usize]);
            on(matches!(s.fmt, NumFmt::Fix(_)), "FIX");
            on(matches!(s.fmt, NumFmt::Sci(_)), "SCI");
            on(s.eng_symbol, "E");
        }
        on(!self.hist.is_empty(), "▲");

        let list = |title, items: Vec<Item>, page, pages| Body::List {
            title,
            items: items.into_iter().map(|i| i.label).collect(),
            page,
            pages,
        };
        let body = match &self.st {
            St::Edit => Body::Calc {
                expr: self.ed.row.clone(),
                cursor: Some(self.ed.cur.clone()),
                suffix: None,
                result: vec![],
                note: None,
            },
            St::Result(r) => Body::Calc {
                expr: self.ed.row.clone(),
                cursor: None,
                suffix: r.suffix.clone(),
                result: if r.lines.is_empty() {
                    vec![r.special.clone().unwrap_or_else(|| r.forms[r.idx].clone())]
                } else {
                    r.lines.clone()
                },
                note: r.note,
            },
            St::Error(e) => Body::Message {
                title: err_name(e.kind).into(),
                lines: vec!["[AC]  :Cancel".into(), "[◀][▶]:Goto".into()],
            },
            St::Msg(t) => Body::Message {
                title: t.to_string(),
                lines: vec!["Bu sürümde yok".into(), "[AC]  :Cancel".into()],
            },
            St::Menu { m, page, .. } => {
                let pages = self.items(*m).1.len().div_ceil(Self::page_size(*m));
                list(self.items(*m).0, self.page_items(*m, *page), *page, pages)
            }
            St::Recall { .. } => Body::List {
                title: "RECALL",
                items: VARS
                    .iter()
                    .map(|v| {
                        let c = &self.ctx.vars[*v as usize];
                        let f = Setup { exact_out: false, ..s.clone() }.forms(c, true);
                        let i = if c.is_real() { 0 } else { f.len() - 1 };
                        format!("{}={}", v.name(), plain(&f[i]))
                    })
                    .collect(),
                page: 0,
                pages: 1,
            },
            St::Prompt(p) => {
                let c = &self.ctx.vars[p.vars[p.i] as usize];
                Body::Prompt {
                    expr: p.main.clone(),
                    name: p.vars[p.i].name(),
                    value: s.forms(c, false).swap_remove(0),
                    input: self.ed.row.clone(),
                    cursor: self.ed.cur.clone(),
                }
            }
        };
        Screen {
            shift: self.shift,
            alpha: self.alpha,
            busy: false,
            status,
            mode: Some(self.mode),
            body,
        }
    }

    /// Panoya kopyalanacak metin: 10 basamak değil, hesaplanan değerin görünen biçimi
    pub fn copy_text(&self) -> Option<String> {
        match &self.st {
            St::Result(r) if r.lines.is_empty() => {
                Some(plain(r.special.as_ref().unwrap_or(&r.forms[r.idx])).replace('−', "-"))
            }
            St::Result(r) => {
                Some(r.lines.iter().map(plain).collect::<Vec<_>>().join("\n").replace('−', "-"))
            }
            _ => None,
        }
    }
    pub fn last_value(&self) -> Option<&C> {
        match &self.st {
            St::Result(r) => Some(&r.val),
            _ => None,
        }
    }
    pub fn error(&self) -> Option<ErrKind> {
        match &self.st {
            St::Error(e) => Some(e.kind),
            _ => None,
        }
    }

    pub fn save(&self) -> String {
        let mut s = format!("setup {}\n", store::setup_out(&self.setup));
        for v in VARS {
            s += &format!("{} {}\n", v.name(), store::c_out(&self.ctx.vars[v as usize]));
        }
        s + &format!("Ans {}\n", store::c_out(&self.ctx.ans))
    }
    pub fn load(&mut self, t: &str) {
        for l in t.lines() {
            let Some((k, v)) = l.split_once(' ') else { continue };
            if k == "setup" {
                if let Some(s) = store::setup_in(v) {
                    self.setup = s;
                }
            } else if let Some(c) = store::c_in(v) {
                if k == "Ans" {
                    self.ctx.ans = c;
                } else if let Some(i) = VARS.iter().position(|x| x.name() == k) {
                    self.ctx.vars[i] = c;
                }
            }
        }
        self.apply_setup();
    }
}

/// Satır tek bir fonksiyon çağrısından mı ibaret: Pol(…)
fn whole_call(r: &[Node]) -> bool {
    let mut d = 0;
    for (i, n) in r.iter().enumerate() {
        match n {
            Node::T(Tok::Fun(_) | Tok::LParen) => d += 1,
            Node::T(Tok::RParen) => {
                d -= 1;
                if d == 0 {
                    return i + 1 == r.len();
                }
            }
            _ => {}
        }
    }
    true
}

/// Yalnızca ° ' " değerleriyle dört işlem: sonuç da ° ' " olarak gösterilir.
fn is_sexagesimal(r: &[Node]) -> bool {
    r.contains(&Node::T(Tok::Dms))
        && r.iter().all(|n| {
            matches!(
                n,
                Node::T(
                    Tok::Digit(_)
                        | Tok::Dot
                        | Tok::Dms
                        | Tok::Add
                        | Tok::Sub
                        | Tok::Mul
                        | Tok::Div
                        | Tok::Neg
                        | Tok::LParen
                        | Tok::RParen
                        | Tok::Ans
                )
            )
        })
}
