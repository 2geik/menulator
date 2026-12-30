"""Rastgele ifadeleri hesap makinesine TUŞ TUŞ bastırır, mpmath (60 basamak) ile karşılaştırır.
Kullanım: python fuzz.py <keysim> <tohum> <adet> [scalar|chain|calculus]"""
import random, subprocess, sys
from fractions import Fraction
from math import comb, perm
from mpmath import mp, mpf
import mpmath as M
mp.dps = 60
EPS = mpf(10) ** -45

class Bad(Exception): pass

def chk(v):
    if isinstance(v, M.mpc):
        if abs(v.imag) > EPS * (1 + abs(v.real)): raise Bad
        v = v.real
    if not M.isfinite(v) or abs(v) >= mpf(10) ** 100: raise Bad
    return mpf(0) if abs(v) < mpf(10) ** -99 else v

def digits(s): return ' '.join(s)

class Gen:
    def __init__(s, r, unit): s.r, s.unit = r, unit
    def rad(s, v): return v * {'deg': M.pi/180, 'rad': 1, 'gra': M.pi/200}[s.unit]
    def unrad(s, v): return v / {'deg': M.pi/180, 'rad': 1, 'gra': M.pi/200}[s.unit]
    def num(s):
        k = s.r.random()
        if k < .55: t = str(s.r.randint(0, 20))
        elif k < .75: t = f'{s.r.randint(0, 999)}.{s.r.randint(0, 999):03d}'
        elif k < .8: t = str(s.r.randint(0, 10**9))
        elif k < .9: return 'S exp', +M.pi
        elif k < .95: return 'A exp', +M.e
        else: t = str(s.r.choice([30, 45, 60, 90, 120, 180, 270, 15, 75, 100, 50]))
        return digits(t), mpf(t)
    def add(s, a, b):
        v = a + b
        return chk(mpf(0) if abs(v) < EPS * abs(a) else v)
    def expr(s, d):
        """(tuşlar, değer) — tuşlar tek terim olarak güvenle kullanılabilir"""
        if d == 0: return s.num()
        r = s.r
        op = r.choice(['+', '-', '*', '/', 'frac', 'sin', 'cos', 'tan', 'asin', 'acos', 'atan', 'ln', 'log',
                       'sqrt', 'cbrt', 'root', 'sq', 'cube', 'inv', 'pow', 'e^', '10^', 'abs', 'logb', 'neg',
                       'sinh', 'cosh', 'tanh', 'asinh', 'acosh', 'atanh', '%', 'mixed', 'fact'])
        ka, a = s.expr(d - 1 if r.random() < .8 else 0)
        if op in '+-*/' or op in ('frac', 'root', 'logb'):
            kb, b = s.expr(r.randint(0, d - 1))
        P = lambda k: f'( {k} )'
        if op == '+': return P(f'{ka} + {kb}'), s.add(a, b)
        if op == '-': return P(f'{ka} - {kb}'), s.add(a, -b)
        if op == '*': return P(f'{ka} * {kb}'), chk(a * b)
        if op in ('/', 'frac'):
            if b == 0: raise Bad
            return (P(f'{ka} / {kb}') if op == '/' else f'frac {ka} > {kb} >'), chk(a / b)
        if op in ('sin', 'cos', 'tan'):
            x = s.rad(a)
            if abs(x) > 1e9: raise Bad  # referansın kendisi basamak kaybeder
            c, n = M.cos(x), M.sin(x)
            lim = EPS * max(1, abs(x))
            if abs(c) < lim: c = mpf(0)
            if abs(n) < lim: n = mpf(0)
            if op == 'tan' and c == 0: raise Bad
            return f'{op} {ka} )', chk({'sin': n, 'cos': c}.get(op) if op != 'tan' else n / c)
        if op in ('asin', 'acos'):
            if abs(a) > 1 + EPS: raise Bad
            a = max(min(a, mpf(1)), mpf(-1))
            return f'S {op[1:]} {ka} )', chk(s.unrad(getattr(M, op)(a)))
        if op == 'atan': return f'S tan {ka} )', chk(s.unrad(M.atan(a)))
        if op in ('ln', 'log'):
            if a <= 0: raise Bad
            return (f'ln {ka} )' if op == 'ln' else f'S neg {ka} )'), chk(M.log(a) if op == 'ln' else M.log10(a))
        if op == 'logb':
            if a <= 0 or b <= 0 or abs(a - 1) < EPS: raise Bad
            return f'log {ka} > {kb} >', chk(M.log(b) / M.log(a))
        if op == 'sqrt':
            if a < 0: raise Bad
            return f'sqrt {ka} >', chk(M.sqrt(a))
        if op == 'cbrt': return f'S sqrt {ka} >', chk(M.sign(a) * M.cbrt(abs(a)))
        if op == 'root':
            if a == 0: raise Bad
            n = r.randint(2, 9)
            if b < 0 and n % 2 == 0: raise Bad
            return f'S pow {n} > {kb} >', chk(M.sign(b) * M.root(abs(b), n))
        if op == 'sq': return P(ka) + ' sq', chk(a * a)
        if op == 'cube': return P(ka) + ' S sq', chk(chk(a * a) * a)
        if op == 'inv':
            if a == 0: raise Bad
            return P(ka) + ' inv', chk(1 / a)
        if op == '%': return P(ka) + ' S ans', chk(a / 100)
        if op == 'pow':
            if r.random() < .5:
                n = r.randint(-9, 12)
                if a == 0 and n <= 0: raise Bad
                return P(ka) + f' pow {"neg " if n < 0 else ""}{digits(str(abs(n)))} >', chk(a ** n)
            kb, b = s.expr(r.randint(0, d - 1))
            if a <= 0: raise Bad
            if abs(b * M.log(a)) > 10**4: raise Bad
            return P(ka) + f' pow {kb} >', chk(a ** b)
        if op == 'e^':
            if a > 10**4: raise Bad
            return f'S ln {ka} >', chk(M.exp(a)) if a > -10**4 else mpf(0)
        if op == '10^':
            if a > 10**4: raise Bad
            return f'S log {ka} >', chk(mpf(10) ** a) if a > -10**4 else mpf(0)
        if op == 'abs': return f'S ( {ka} >', abs(a)
        if op == 'neg': return f'( neg {ka} )', -a
        if op == 'fact':
            n = r.randint(0, 69)
            return f'( {digits(str(n))} S inv )', chk(M.factorial(n))
        if op == 'mixed':
            w, n, q = r.randint(1, 50), r.randint(1, 50), r.randint(1, 50)
            return f'S frac {digits(str(w))} > {digits(str(n))} > {digits(str(q))} >', w + mpf(n) / q
        i = ['sinh', 'cosh', 'tanh', 'asinh', 'acosh', 'atanh'].index(op)
        if op in ('sinh', 'cosh') and abs(a) > 1000: raise Bad
        if op == 'tanh' and abs(a) > 10**4: return f'optn 1 3 {ka} )', M.sign(a)
        if op == 'acosh' and a < 1 - EPS: raise Bad
        if op == 'acosh': a = max(a, mpf(1))
        if op == 'atanh' and abs(a) >= 1 - EPS: raise Bad
        return f'optn 1 {i+1} {ka} )', chk(getattr(M, op)(a))

UNITS = {'deg': '', 'rad': 'S menu 2 2 ', 'gra': 'S menu 2 3 '}

def scalar(r):
    unit = r.choice(list(UNITS))
    g = Gen(r, unit)
    while True:
        try: k, v = g.expr(r.randint(1, 4))
        except (Bad, ZeroDivisionError, OverflowError): continue
        return UNITS[unit] + k + ' =', v

def chain(r):
    """Parantezsiz zincir: öncelik kuralları, kesin rasyonel referansla.
    sonek > (−) > ×'sız çarpım > nPr nCr > × ÷ > + −"""
    while True:
        def atom():
            n = r.randint(1, 9); k, v = str(n), Fraction(n)
            if r.random() < .25: k, v = k + ' sq', v * v
            elif r.random() < .1: k, v = k + ' S inv', Fraction(M.factorial(n).__int__())
            elif r.random() < .1: k, v = k + ' inv', 1 / v
            if r.random() < .15: k, v = 'neg ' + k, -v
            return k, v
        def implicit():
            k, v = atom()
            while r.random() < .25:
                a, b, c = r.randint(1, 9), r.randint(1, 9), r.choice([0, 1])
                if c: k += f' ( {a} + {b} )'; v *= a + b
                else: k += f' frac {a} > {b} >'; v *= Fraction(a, b)
                # kesir tuşu soldaki terimi paya alır; bunu önlemek için parantezli biçim
                if not c: raise_frac = True; return None
            return k, v
        def perm_():
            x = implicit()
            if x is None: return None
            k, v = x
            if r.random() < .15:
                n, q = r.randint(3, 12), r.randint(0, 3); f = r.choice(['*', '/'])
                return f'{digits(str(n))} S {f} {q}', Fraction((perm if f == '*' else comb)(n, q))
            return k, v
        def level(sub, ops, p):
            x = sub()
            if x is None: return None
            k, v = x
            while r.random() < p:
                y = sub()
                if y is None: return None
                o = r.choice(ops); k += f' {o} {y[0]}'
                v = {'+': lambda: v + y[1], '-': lambda: v - y[1], '*': lambda: v * y[1], '/': lambda: v / y[1]}[o]()
            return k, v
        x = level(lambda: level(perm_, ['*', '/'], .5), ['+', '-'], .6)
        if x: return x[0] + ' =', mpf(x[1].numerator) / x[1].denominator

def calculus(r):
    """Rastgele düzgün fonksiyonlar: ∫ (ilkel fonksiyonla), d/dx ve Σ"""
    a, b, c = r.randint(1, 5), r.randint(1, 5), r.randint(1, 4)
    X = 'x'
    F = [  # (tuşlar, f, f', ilkel)
        (f'{a} {X} pow {b} > + {c}', lambda x: a*x**b + c, lambda x: a*b*x**(b-1), lambda x: mpf(a)*x**(b+1)/(b+1) + c*x),
        (f'sin {a} {X} + {b} )', lambda x: M.sin(a*x+b), lambda x: a*M.cos(a*x+b), lambda x: -M.cos(a*x+b)/a),
        (f'S ln neg {a} {X} > * {X}', lambda x: x*M.exp(-a*x), lambda x: (1-a*x)*M.exp(-a*x), lambda x: -M.exp(-a*x)*(a*x+1)/a**2),
        (f'ln {X} + {a} )', lambda x: M.log(x+a), lambda x: 1/(x+a), lambda x: (x+a)*M.log(x+a) - x),
        (f'frac {a} > {X} sq + {b} >', lambda x: a/(x*x+b), lambda x: -2*a*x/(x*x+b)**2, lambda x: a/M.sqrt(b)*M.atan(x/M.sqrt(b))),
        (f'sqrt {X} + {a} >', lambda x: M.sqrt(x+a), lambda x: 1/(2*M.sqrt(x+a)), lambda x: 2*(x+a)**mpf(1.5)/3),
        (f'S ( {X} - {a} >', lambda x: abs(x-a), None, lambda x: (x-a)*abs(x-a)/2),
    ]
    k, f, df, I = r.choice(F)
    lo, hi = r.randint(0, 4), r.randint(0, 40)
    pre = UNITS['rad']
    m = r.choice(['int', 'int', 'diff', 'sum'])
    if m == 'diff' and df: return f'{pre}S int {k} > {digits(str(hi))} . 5 =', df(mpf(hi) + mpf(1)/2)
    if m == 'sum': return f'{pre}S x {k} > {lo} > {digits(str(lo+hi))} =', M.fsum(f(mpf(i)) for i in range(lo, lo+hi+1))
    return f'{pre}int {k} > {lo} > {digits(str(hi))} =', I(mpf(hi)) - I(mpf(lo))

def main():
    exe, seed, n = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    kind = {'scalar': scalar, 'chain': chain, 'calculus': calculus}[sys.argv[4]]
    tol = mpf(10) ** (-19 if kind is calculus else -24)
    r = random.Random(seed)
    cases = [kind(r) for _ in range(n)]
    out = subprocess.run([exe], input='\n'.join(k for k, _ in cases), capture_output=True, text=True, timeout=50)
    if out.stderr: print(out.stderr[:600])
    out = out.stdout.splitlines()
    assert len(out) == n, (len(out), n)
    bad = 0; worst = mpf(0)
    for (k, v), o in zip(cases, out):
        p = o.split(' | ')
        try: got = mpf(p[2])
        except Exception: got = None
        err = None if got is None else (abs(got) if v == 0 else abs(got - v) / abs(v))
        if v != 0 and abs(v) < mpf(10) ** -30: err = err and err / mpf(10) ** 12  # 1−küçük kaybı
        if got == 0 and abs(v) < EPS: err = mpf(0)
        if err is None or err > tol:
            bad += 1
            if bad <= 8: print('UYUŞMUYOR', k, '\n   beklenen', M.nstr(v, 25), '\n   çıkan   ', o)
        else: worst = max(worst, err)
    print(f'{sys.argv[4]} tohum={seed}: {n - bad}/{n} doğru, en büyük bağıl hata {M.nstr(worst, 3)}')
    sys.exit(bad > 0)
main()
