//! Menulator: menü çubuğunda fx-991EX dizilimli hesap makinesi.

mod ui;

fn main() {
    #[cfg(feature = "snapshot")]
    {
        let a: Vec<String> = std::env::args().skip(1).collect();
        if a.first().is_some_and(|x| x == "--snapshot") {
            return ui::app::snapshot(&a[1..]);
        }
        if a.first().is_some_and(|x| x == "--selftest") {
            return ui::app::selftest(a[1].clone());
        }
    }
    ui::app::run();
}
