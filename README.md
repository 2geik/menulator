# Menulator

A native scientific calculator that lives in the macOS menu bar. Click the icon and a full calculator pops up, with the same key layout as the Casio fx-991EX and textbook-style input and output.

Written in Rust, drawn with AppKit. No web view, no Electron: the app is about 1 MB.

<p align="center">
  <img src="docs/light.png" width="330" alt="Menulator in light mode, showing the integral of x squared from 1 to 5 equal to 124/3">
  &nbsp;&nbsp;
  <img src="docs/dark.png" width="330" alt="Menulator in dark mode, showing sin 15 degrees as an exact radical">
</p>

## Features

- **Textbook display.** Fractions, roots, powers, integrals and sums are entered and shown the way you write them, with a cursor you can move through every slot.
- **Exact results.** `sin 60°` gives √3/2 and `1÷3+1÷6` gives 1/2. Press `S⇔D` to switch between the exact, recurring and decimal forms.
- **Calculus and solving.** Definite integrals, derivatives at a point, Σ sums, `SOLVE` for equations in x and `CALC` for evaluating a formula with different values.
- **Everyday functions.** Trigonometric, hyperbolic, logarithms in any base, factorials, nPr/nCr, prime factorization, degrees-minutes-seconds, polar/rectangular conversion, random numbers and engineering notation.
- **Memory.** Variables A–F, M, x and y, `Ans`, history on the ▲▼ keys, and undo. Memory and settings survive a restart.
- **Complex and Base-N modes**, including and/or/xor/xnor on 32-bit integers.
- **47 scientific constants** (CODATA 2022) and **40 unit conversions**.
- **Mouse or keyboard**, light and dark mode, and labelled keys for VoiceOver.

Statistics, tables, matrices, vectors, the equation mode and QR codes are not implemented yet.

## Install

There is no prebuilt download yet, so you build it yourself. You need a recent [Rust toolchain](https://rustup.rs) and the Xcode command line tools.

```bash
git clone https://github.com/2geik/menulator.git
cd menulator
./build-app.sh
open dist/Menulator.app
```

To keep it, move `dist/Menulator.app` to your Applications folder. It has been developed and tested on Apple silicon with macOS 27.

## Usage

Left-click the menu bar icon to open or close the calculator. Right-click it to quit.

| Keyboard | Action |
| --- | --- |
| `0`–`9` `+` `-` `*` `/` `^` `(` `)` `!` `%` | As written |
| `Enter` or `=` | Calculate |
| `Esc` | AC, or close when the display is empty |
| Arrow keys, `Backspace` | Move, delete |
| `s` `c` `t` `l` `g` `r` | sin, cos, tan, ln, log, √ |
| `p` `e` `x` `y` `A`–`F` `M` `a` | π, e, variables, Ans |
| `⌘C` `⌘V` `⌘Z` `⌘Q` | Copy result, paste expression, undo, quit |

As on the original, multiplication without a sign binds tighter than division: `6÷2(1+2)` is 1.

## Accuracy

Values stay exact as long as possible, as sums of rational multiples of √n and πᵏ, so `0.1+0.2−0.3` is exactly 0. Everything else uses 192-bit floating point (about 57 digits), of which 10 are displayed.

The engine is tested by pressing keys, not by calling internal functions:

- **Differential fuzzing.** Random expressions are typed key by key and compared with [mpmath](https://mpmath.org) at 60 digits. The latest run covered 21,600 cases with no mismatches: 15,000 nested expressions, 6,000 operator-precedence chains and 600 integrals, derivatives and sums.
- **Behaviour tests.** These cover display formats, memory, editing, error handling, SOLVE, CALC and each mode, plus a run that presses random keys to look for crashes.

```bash
cargo test --profile quick

pip install mpmath
cargo build --profile quick --bin keysim
python tests/reference/fuzz.py target/quick/keysim 1 4000 scalar    # or: chain, calculus
```

## Project layout

| Path | Contents |
| --- | --- |
| `src/calc` | The calculator engine, independent of the UI: numbers, parser, evaluator, numerical methods, key handling |
| `src/ui` | AppKit interface: menu bar item, popover, keys, math layout |
| `src/bin/keysim.rs` | Command-line tool that presses keys and prints the result |
| `tests` | Behaviour tests and the mpmath fuzzer |

Code comments and a few interface strings are in Turkish.

## Disclaimer

This is an independent project. It is not affiliated with or endorsed by Casio. Casio and ClassWiz are trademarks of Casio Computer Co., Ltd.
