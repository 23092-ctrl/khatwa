use mathe::exercises::{Rng, TOPICS, exercise, work};
use mathe::expr::Arena;
use mathe::{Lang, MathError, derive, parse, solve};

fn d(input: &str) -> String {
    let w = derive(input, Lang::En).unwrap_or_else(|e| panic!("{input}: {e:?}"));
    assert!(w.verified, "{input}: not verified");
    w.answer.trim_start_matches("f'(x) = ").to_string()
}

fn s(input: &str, complex: bool) -> String {
    let w = solve(input, Lang::En, complex).unwrap_or_else(|e| panic!("{input}: {e:?}"));
    assert!(w.verified, "{input}: not verified");
    w.answer
}

#[test]
fn derivatives_in_bac_form() {
    let cases = [
        ("3x^2 - 2x + 1", "6x - 2"),
        ("x e^x", "(x + 1)e^x"),
        ("(x+1)e^x", "(x + 2)e^x"),
        ("(2x+1)/(x-3)", "-7/(x - 3)^2"),
        ("x/(x^2+1)", "(1 - x^2)/(x^2 + 1)^2"),
        ("ln(x^2+1)", "2x/(x^2 + 1)"),
        ("sqrt(3x+1)", "3/(2√(3x + 1))"),
        ("(2x-1)^3", "6(2x - 1)^2"),
        ("sin(2x) + cos x", "2cos(2x) - sin(x)"),
        ("e^(-x^2)", "-2x·e^(-x^2)"),
        ("x^2 ln x", "2x·ln(x) + x"),
        ("(ln x)/x", "(1 - ln(x))/x^2"),
        ("1/x", "-1/x^2"),
        ("√x", "1/(2√x)"),
        ("sinx + lnx", "cos(x) + 1/x"),
        ("xe^2x", "(2x + 1)e^(2x)"),
        ("e^-x", "-e^(-x)"),
        ("x e^-2x + 1", "(1 - 2x)e^(-2x)"),
        ("2x^3lnx", "6x^2·ln(x) + 2x^2"),
        ("3x/(x+1)", "3/(x + 1)^2"),
        ("7", "0"),
    ];
    for (f, want) in cases {
        assert_eq!(d(f), want, "derivative of {f}");
    }
}

#[test]
fn equations_in_r_and_c() {
    let cases = [
        ("2x + 3 = 7", false, "S = {2}"),
        ("x^2 - 5x + 6 = 0", false, "S = {2 ; 3}"),
        ("x^2 - 2x - 1 = 0", false, "S = {1 - √2 ; 1 + √2}"),
        ("2x^2 - 2x - 1 = 0", false, "S = {(1 - √3)/2 ; (1 + √3)/2}"),
        ("4x^2 - 4x + 1 = 0", false, "S = {1/2}"),
        ("x^2 + 1 = 0", false, "S = ∅"),
        ("x^3 - 6x^2 + 11x - 6 = 0", false, "S = {1 ; 2 ; 3}"),
        ("2x^3 - 3x^2 - 3x + 2 = 0", false, "S = {-1 ; 1/2 ; 2}"),
        ("x^3 - 1 = 0", false, "S = {1}"),
        ("x + 1 = x + 1", false, "S = ℝ"),
        ("x + 1 = x", false, "S = ∅"),
        ("z^2 - 2z + 5 = 0", true, "S = {1 - 2i ; 1 + 2i}"),
        ("z^2 + z + 1 = 0", true, "S = {(-1 - i√3)/2 ; (-1 + i√3)/2}"),
        ("z^2 + 2 = 0", true, "S = {-i√2 ; i√2}"),
        ("z^3 - 1 = 0", true, "S = {1 ; (-1 - i√3)/2 ; (-1 + i√3)/2}"),
    ];
    for (eq, complex, want) in cases {
        assert_eq!(s(eq, complex), want, "{eq}");
    }
}

#[test]
fn steps_follow_the_method() {
    let w = solve("x^3 - 6x^2 + 11x - 6 = 0", Lang::Fr, false).unwrap();
    assert_eq!(w.question, "Résoudre dans ℝ l'équation x^3 - 6x^2 + 11x - 6 = 0.");
    assert!(w.steps[0].starts_with("1 est une racine évidente"));
    assert!(w.steps[1].contains("P(x) = (x - 1)(x^2 - 5x + 6)"));
    assert!(w.steps.iter().any(|s| s.contains("Δ = b² - 4ac = 1")));

    let w = derive("2x^3lnx", Lang::En).unwrap();
    assert_eq!(w.steps.len(), 1);
    assert!(w.steps[0].contains("u = 2x^3 and v = ln(x)"), "{}", w.steps[0]);

    let w = derive("x^2 ln x", Lang::Ar).unwrap();
    // Formulas are wrapped in Unicode isolates (LRI … PDI) inside Arabic sentences.
    assert_eq!(w.question.replace(['\u{2066}', '\u{2069}'], ""), "احسب مشتقة الدالة f(x) = x^2·ln(x).");
    assert!(w.question.contains("\u{2066}f(x) = x^2·ln(x)\u{2069}."));
    assert_eq!(w.steps.len(), 1);
    assert!(w.steps[0].contains("جداء"));
}

#[test]
fn errors_are_reported_not_panicked() {
    assert_eq!(derive("2x +", Lang::En), Err(MathError::Parse(4)));
    assert_eq!(derive("2x $ 1", Lang::En), Err(MathError::Parse(3)));
    assert_eq!(derive("ln(0)", Lang::En), Err(MathError::Domain));
    assert_eq!(derive("1/0", Lang::En), Err(MathError::DivZero));
    assert_eq!(solve("z^5 + 2 = 0", Lang::En, true), Err(MathError::Unsupported));
    assert_eq!(solve("x^5 + 1 = 0", Lang::En, false).unwrap().answer, "S = {-1}");
    assert_eq!(solve("x = 100000000000000000000^2", Lang::En, false), Err(MathError::Overflow));
}

#[test]
fn equal_expressions_share_one_node() {
    let mut a = Arena::new();
    let p = parse::parse(&mut a, "x + 1").unwrap();
    let q = parse::parse(&mut a, "1 + x").unwrap();
    let r = parse::parse(&mut a, "(x + 1)^1").unwrap();
    assert_eq!((p, p), (q, r));
    let z = parse::parse(&mut a, "x - x").unwrap();
    assert_eq!(a.as_num(z), Some(mathe::rat::Rat::ZERO));
}

/// Every language file has the same sentences, with the same placeholders, as English.
#[test]
fn language_files_match_english() {
    let files = [
        ("fr", include_str!("../lang/fr.txt")),
        ("ar", include_str!("../lang/ar.txt")),
        ("mey", include_str!("../lang/mey.txt")),
    ];
    let entries = |t: &'static str| -> Vec<(&'static str, &'static str)> {
        t.lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once(" = "))
            .map(|(k, v)| (k.trim(), v.trim()))
            .collect()
    };
    let holes = |v: &str| -> Vec<usize> {
        let mut h: Vec<usize> = (0..8).filter(|n| v.contains(&format!("{{{n}}}"))).collect();
        h.sort();
        h
    };
    let en = entries(include_str!("../lang/en.txt"));
    for (code, text) in files {
        let other = entries(text);
        for (k, v) in &other {
            let e = en.iter().find(|(ek, _)| ek == k).unwrap_or_else(|| panic!("{code}: unknown key {k}"));
            assert_eq!(holes(v), holes(e.1), "{code}: placeholders of {k}");
        }
        if code != "mey" {
            for (k, _) in &en {
                assert!(other.iter().any(|(ok, _)| ok == k), "{code}: missing {k}");
            }
        }
    }
}

#[test]
fn generated_exercises_are_all_verified_and_reproducible() {
    let mut rng = Rng::new(42);
    for n in 0..1600 {
        let topic = TOPICS[n % TOPICS.len()];
        let (task, input) = exercise(&mut rng, topic);
        for lang in [Lang::En, Lang::Fr, Lang::Ar] {
            let w = work(task, &input, lang).unwrap_or_else(|e| panic!("{topic} {input}: {e:?}"));
            assert!(w.verified, "{topic} {input} ({lang:?})");
        }
    }
    let first = |seed| {
        let mut r = Rng::new(seed);
        TOPICS.map(|t| exercise(&mut r, t).1)
    };
    assert_eq!(first(9), first(9));
    assert_ne!(first(9), first(10));
}

#[test]
fn limits_of_the_bac() {
    let cases = [
        ("(2x^2+1)/(x^2-3)", "+inf", "2"),
        ("x^3 - 5x^2", "-inf", "-∞"),
        ("x e^(-x)", "+inf", "0"),
        ("ln(x)/x", "+inf", "0"),
        ("x ln x", "0+", "0"),
        ("ln x", "0+", "-∞"),
        ("1/x", "0-", "-∞"),
        ("1/x", "0", "∄"),
        ("(x^2-1)/(x-1)", "1", "2"),
        ("(x^2+x-2)/(x^2-1)", "1", "3/2"),
        ("sin(x)/x", "0", "1"),
        ("(e^x - 1)/x", "0", "1"),
        ("ln(1+x)/x", "0", "1"),
        ("(1 - cos x)/x^2", "0", "1/2"),
        ("(√(x+1) - 1)/x", "0", "1/2"),
        ("√(x^2+1) - x", "+inf", "0"),
        ("e^x - x^2", "+inf", "+∞"),
        ("ln(x+1) - ln(x)", "+inf", "0"),
        ("x(e^(1/x) - 1)", "+inf", "1"),
        ("e^(1/x)", "0-", "0"),
        ("(x+1)/(x-2)", "2+", "+∞"),
        ("x + sin x", "+inf", "+∞"),
        ("sin x", "+inf", "∄"),
        ("x^2 + 3x - 1", "2", "9"),
    ];
    for (f, at, want) in cases {
        let w = mathe::limit(f, at, Lang::En).unwrap_or_else(|e| panic!("{f} at {at}: {e:?}"));
        let got = w.answer.split(" = ").nth(1).unwrap().split(" as").next().unwrap();
        assert_eq!(got, want, "lim {f} at {at}");
        assert!(w.verified || want == "∄", "lim {f} at {at} not verified");
    }
}

#[test]
fn function_studies() {
    let w = mathe::study("x^3 - 3x + 1", Lang::Fr).unwrap();
    assert!(w.verified);
    assert!(w.steps.iter().any(|s| s == "f admet un maximum local en x = -1 : f(-1) = 3."), "{:#?}", w.steps);
    assert!(w.answer.contains("-∞  ↗  3   ↘  -1  ↗  +∞"), "{}", w.answer);

    let w = mathe::study("(x^2+1)/(x-1)", Lang::En).unwrap();
    assert!(w.steps.iter().any(|s| s == "Domain: f is defined on D = ℝ \\ {1}."), "{:#?}", w.steps);
    assert!(w.steps.iter().any(|s| s == "The line x = 1 is a vertical asymptote."));
    assert!(w.steps.iter().any(|s| s == "The line y = x + 1 is an oblique asymptote at +∞."));
    assert!(w.steps.iter().any(|s| s == "f has a local minimum at x = 1 + √2: f(1 + √2) = 2 + 2√2."));

    let w = mathe::study("x ln x", Lang::Fr).unwrap();
    assert!(w.steps.iter().any(|s| s == "Ensemble de définition : f est définie sur D = ]0 ; +∞[."));
    assert!(w.steps.iter().any(|s| s == "f est décroissante sur ]0 ; 1/e]."), "{:#?}", w.steps);

    let w = mathe::study("(x+1)e^(-x)", Lang::Ar).unwrap();
    assert!(w.steps.iter().any(|s| s.contains("y = 0") && s.contains("+∞")));
}

#[test]
fn equations_and_inequalities_beyond_polynomials() {
    let cases = [
        ("e^(2x) - 3e^x + 2 = 0", "S = {0 ; ln(2)}"),
        ("ln(x) = 2", "S = {e^2}"),
        ("ln(x)^2 - ln x - 2 = 0", "S = {1/e ; e^2}"),
        ("(x-1)/(x+2) = 3", "S = {-7/2}"),
        ("x e^x - e^x = 0", "S = {1}"),
        ("|2x - 1| = 3", "S = {-1 ; 2}"),
        ("e^x = x + 2", "S = {≈-1.8414 ; ≈1.1462}"),
        ("x^4 - 5x^2 + 4 = 0", "S = {-2 ; -1 ; 1 ; 2}"),
        ("x^2 - 4 >= 0", "S = ]-∞ ; -2] ∪ [2 ; +∞["),
        ("(x-1)/(x+2) < 0", "S = ]-2 ; 1["),
        ("ln(x) > 1", "S = ]e ; +∞["),
        ("e^x - 1 <= 0", "S = ]-∞ ; 0]"),
        ("x^2 + 1 < 0", "S = ∅"),
    ];
    for (q, want) in cases {
        let w = solve(q, Lang::Fr, false).unwrap_or_else(|e| panic!("{q}: {e:?}"));
        assert_eq!(w.answer, want, "{q}");
        assert!(w.verified, "{q} not verified");
    }
}

#[test]
fn antiderivatives_and_integrals() {
    let cases = [
        ("3x^2 - 2x + 5", "x^3 - x^2 + 5x"),
        ("1/x", "ln(|x|)"),
        ("e^(2x+1)", "e^(2x + 1)/2"),
        ("cos(3x)", "sin(3x)/3"),
        ("2x/(x^2+1)", "ln(x^2 + 1)"),
        ("x e^(x^2)", "e^(x^2)/2"),
        ("ln(x)/x", "ln(x)^2/2"),
        ("x e^x", "(x - 1)e^x"),
        ("x^2 e^(-x)", "(-x^2 - 2x - 2)e^(-x)"),
        ("ln x", "x·ln(x) - x"),
        ("1/(x^2-1)", "ln(|x - 1|)/2 - ln(|x + 1|)/2"),
        ("1/(x-1)^2", "-1/(x - 1)"),
        ("x sin x", "sin(x) - x·cos(x)"),
        ("tan x", "-ln(|cos(x)|)"),
        ("1/√x", "2√x"),
    ];
    for (f, want) in cases {
        let w = mathe::primitive(f, Lang::En).unwrap_or_else(|e| panic!("{f}: {e:?}"));
        assert_eq!(w.answer, format!("F(x) = {want} + C"), "∫ {f}");
        assert!(w.verified, "∫ {f} not verified");
    }
    for (f, lo, hi, want) in [("x e^x", "0", "1", "1"), ("1/x", "1", "e", "1"), ("2x/(x^2+1)", "0", "1", "ln(2)"), ("cos x", "0", "pi/2", "1")] {
        let w = mathe::integral(f, lo, hi, Lang::En).unwrap();
        assert!(w.answer.ends_with(&format!("= {want}")), "{}", w.answer);
        assert!(w.verified);
    }
}

#[test]
fn complex_numbers() {
    for (z, want) in [
        ("1 + i", "z = 1 + i, |z| = √2, arg(z) = π/4"),
        ("(1+i)/(1-i)", "z = i, |z| = 1, arg(z) = π/2"),
        ("√3 + i", "z = √3 + i, |z| = 2, arg(z) = π/6"),
        ("(1 + i√3)^3", "z = -8, |z| = 8, arg(z) = π"),
        ("2e^(i pi/3)", "z = 1 + i√3, |z| = 2, arg(z) = π/3"),
        ("3 - 4i", "z = 3 - 4i, |z| = 5, arg(z) = ≈-0.9273"),
    ] {
        let w = mathe::complex_forms(z, Lang::En).unwrap();
        assert_eq!(w.answer, want);
        assert!(w.verified, "{z}");
    }
    for (eq, want) in [
        ("z^2 - (1+i)z + i = 0", "S = {i ; 1}"),
        ("z^3 = 8", "S = {2 ; -1 - i√3 ; -1 + i√3}"),
        ("z^2 = -3 + 4i", "S = {-1 - 2i ; 1 + 2i}"),
        ("(1+i)z = 2", "S = {1 - i}"),
    ] {
        let w = solve(eq, Lang::En, true).unwrap_or_else(|e| panic!("{eq}: {e:?}"));
        assert_eq!(w.answer, want, "{eq}");
        assert!(w.verified, "{eq}");
    }
    for (t, want) in [
        ("iz + 1", "rotation of centre Ω(1/2 + i/2) and angle π/2"),
        ("2z - 1", "homothety of centre Ω(1) and ratio 2"),
        ("(1+i)z + 2", "similarity of centre Ω(2i), ratio √2 and angle π/4"),
        ("z + 3 - i", "translation by the vector of affix 3 - i"),
    ] {
        assert!(mathe::transformation(t, Lang::En).unwrap().answer.contains(want), "{t}");
    }
}

#[test]
fn arithmetic_probability_statistics_systems() {
    for (c, want) in [
        ("gcd 84 36", "PGCD = 12"),
        ("gcd 36 84", "PGCD = 12"),
        ("bezout 17 5", "17·(-2) + 5·(7) = 1"),
        ("dioph 17 5 3", "x = -6 + 5k, y = 21 - 17k (k ∈ ℤ)"),
        ("dioph 4 6 3", "S = ∅"),
        ("powmod 3 2026 7", "3^2026 ≡ 4 [7]"),
        ("congr 3 4 7", "x ≡ 6 [7]"),
        ("factor 360", "360 = 2^3 × 3^2 × 5"),
        ("comb 10 3", "C(10, 3) = 120"),
        ("binom 5 1/3 2", "P(X = 2) = 80/243 ≈ 0,3292"),
        ("law 0, 1, 2 ; 1/4, 1/2, 1/4", "E(X) = 1, V(X) = 1/2"),
        ("regress 1, 2, 3, 4 ; 2, 4, 5, 8", "y = 19x/10, r = 19√15/75"),
        ("system x + y = 3 ; 2x - y = 0", "x = 1, y = 2"),
        ("system x + y = 6 ; y + z = 3 ; x + z = 5", "x = 4, y = 2, z = 1"),
        ("system x + y + z = 6 ; x - y = -1 ; 2x + z = 5", "Pas de solution unique (aucune, ou une infinité)."),
    ] {
        let w = mathe::run(c, Lang::Fr).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        assert_eq!(w.answer, want, "{c}");
    }
}

#[test]
fn sequences_differential_equations_geometry() {
    for (c, want) in [
        ("tangent x^2 ln x at 1", "y = x - 1"),
        ("sequence (2n+1)/(n+1)", "lim uₙ = 2 as n → +∞."),
        ("recur 0.5u + 3 ; 2", "uₙ = 6 - 4(1/2)^n."),
        ("recur 3u ; -1", "uₙ = -3^n."),
        ("recur u + 4 ; 1", "uₙ = 4n + 1."),
        ("ode y' = 2y + 3", "y = A·e^(2x) - 3/2"),
        ("ode y' + y = 0 ; y(0) = 2", "y = 2e^(-x)"),
        ("ode y'' + 4y = 0 ; y(0) = 1 ; y'(0) = 2", "y = cos(2x) + sin(2x)"),
        ("ode y'' - 3y' + 2y = 0", "y = A·e^x + B·e^(2x)"),
        ("ode y'' + 2y' + 5y = 0", "y = (A·cos(2x) + B·sin(2x))e^(-x)"),
        ("plane A(1,0,0) B(0,1,0) C(0,0,1)", "x + y + z - 1 = 0"),
        ("distance (1,2,3) ; x + y + z - 1 = 0", "d = 5√3/3"),
        ("vectors u(1,2,3) v(4,5,6)", "u·v = 32, u ∧ v = (-3 ; 6 ; -3)"),
    ] {
        let w = mathe::run(c, Lang::En).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        assert_eq!(w.answer, want, "{c}");
        assert!(w.verified, "{c}");
    }
}

#[test]
fn barycentres_analytic_geometry_conics_matrices() {
    for (c, want) in [
        ("bary A(1,2):2 ; B(3,4):-1 ; C(0,1):1", "G(-1/2 ; 1/2)"),
        ("locus A(0,0):1 ; B(4,0):1 = 16", "L'ensemble est le cercle de centre G(2 ; 0) et de rayon 2."),
        ("line A(1,2) B(3,5)", "3x - 2y + 1 = 0"),
        ("lines 2x + y = 3 ; x - y = 0", "(1 ; 1)"),
        ("dline (1,2) ; 3x + 4y - 5 = 0", "d = 6/5"),
        ("conic x^2 + y^2 - 4x + 2y - 4 = 0", "C'est le cercle de centre (2 ; -1) et de rayon 3."),
        ("conic 9x^2 + 4y^2 - 36 = 0", "X^2/4 + Y^2/9 = 1 : c'est une ellipse de centre (0 ; 0), de demi-axes 2 et 3."),
        ("conic x^2 - 4y^2 - 4 = 0", "X^2/4 - Y^2 = 1 : c'est une hyperbole de centre (0 ; 0), avec a = 2 et b = 1."),
        ("conic y^2 - 4x = 0", "y^2 = 4x : c'est une parabole de sommet (0 ; 0), de foyer (1 ; 0) et de directrice x = -1."),
        ("matrix det [1 2 0 ; 0 1 1 ; 1 0 1]", "det = 3"),
        ("matrix inv [2 1 ; 1 1]", "[1 -1 ; -1 2]"),
        ("matrix eigen [4 1 ; 2 3]", "λ = 2 ; 5"),
        ("matrix pow [1 1 ; 0 1] 5", "[1 5 ; 0 1]"),
        ("matrix pow [4 1 ; 2 3] n", "[2^n/3 + 2·5^n/3 -2^n/3 + 5^n/3 ; 2·5^n/3 - 2·2^n/3 5^n/3 + 2·2^n/3]"),
        ("matrix solve [2 1 ; 1 1] (3 ; 2)", "X = (1 ; 1)"),
        ("affine x - y + 1 ; x + y", "C'est la similitude directe de centre Ω(i), de rapport √2 et d'angle π/4."),
        ("affine y ; x", "|a| = 1 et elle a des points fixes : c'est la symétrie orthogonale d'axe passant par (0 ; 0) et d'angle π/4."),
    ] {
        let w = mathe::run(c, Lang::Fr).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        assert_eq!(w.answer, want, "{c}");
    }
}

#[test]
fn official_syllabus_additions() {
    for (c, want) in [
        ("area x^2 - 1 from 0 to 2", "A = 2"),
        ("area sin x from 0 to 2pi", "A = 4"),
        ("mean x^2 from 0 to 3", "μ = 3"),
        ("sum 2k + 1 from 0 to n", "S = n^2 + 2n + 1"),
        ("sum k^2 from 1 to 10", "S = 385"),
        ("inter A(1,0,0) B(1,1,1) ; x + y + z - 6 = 0", "(1 ; 5/2 ; 5/2)"),
        ("bayes 0.3 ; 0.4 ; 0.1", "P(B) = 19/100, P(A|B) = 12/19"),
        ("fluct 0.5 100 0.6", "I = [0,4020 ; 0,5980]"),
        ("confidence 0.42 400", "[0,3700 ; 0,4700]"),
    ] {
        let w = mathe::run(c, Lang::Fr).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        assert_eq!(w.answer, want, "{c}");
        assert!(w.verified, "{c}");
    }
    let w = mathe::run("param cos t ; sin(2t)", Lang::Fr).unwrap();
    assert!(w.answer.contains("1  ↘  √2/2  ↘  -√2/2  ↘  -1"), "{}", w.answer);
    let w = mathe::run("param t^2 - 2t ; t^3 - 3t at 0", Lang::Fr).unwrap();
    assert!(w.steps.iter().any(|s| s.contains("tangente horizontale au point (3 ; 2)")));
    assert!(w.steps.iter().any(|s| s.contains("V = (-2 ; -3)")));
}

#[test]
fn annales_style_complex_and_transformations() {
    for (c, want) in [
        ("solvec z^3 + (1 - i)z^2 + (3 - 2i)z - 5 - 5i = 0", "S = {1 + i ; -1 - 2i ; -1 + 2i}"),
        ("solvec z^3 - (1+i)z^2 + (2 + i)z - 2i = 0", "S = {i ; 1/2 - i√7/2 ; 1/2 + i√7/2}"),
        ("similarity 1 -> i ; i -> -1", "|a| = 1 : c'est la rotation de centre Ω(0) et d'angle π/2."),
        ("antisimilarity 1 -> 1 ; i -> -i", "|a| = 1 et a·b̄ + b = 0 : elle a des points fixes, c'est une réflexion (un antidéplacement)."),
    ] {
        let w = mathe::run(c, Lang::Fr).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        assert_eq!(w.answer, want, "{c}");
        assert!(w.verified, "{c}");
    }
}

/// The same seed gives the same exercise in every language, so a question set in French can
/// be explained in Arabic or English.
#[test]
fn quizzes_match_across_languages() {
    use mathe::{quiz, Lang};
    let mut fams: Vec<String> = quiz::CHAPTERS.iter().map(|c| c.to_string()).collect();
    fams.extend(mathe::phys::CHAPTERS.iter().map(|c| format!("phys.{c}")));
    fams.push("genetics".into());
    let mut bad = Vec::new();
    for f in &fams {
        for seed in 1..15 {
            let (Ok(a), Ok(b), Ok(c)) = (quiz::quiz(f, seed, Lang::Fr), quiz::quiz(f, seed, Lang::Ar), quiz::quiz(f, seed, Lang::En)) else { continue };
            if a.right != b.right || a.right != c.right || a.choices.len() != b.choices.len() || a.choices.len() != c.choices.len() {
                bad.push(format!("{f} {seed}"));
            }
        }
    }
    // A few exercises differ (wrong choices worded differently); the app then takes the next seed.
    assert!(bad.len() * 20 < fams.len() * 14, "{} mismatches: {bad:?}", bad.len());
}

/// Lettres originales: inheritance and measures questions are not taken for physics
/// (which the app asks first), and math questions are not taken for measures.
#[test]
fn literary_questions_route() {
    use mathe::steps::Lang;
    for q in [
        "توفي عن زوجة وبنتين وأب وترك 240000 أوقية. فروض المسألة: ثمن للزوجة و2/3 للبنتين و1/6 للأب والباقي للأب تعصيبا",
        "كم درهما في 7 مثاقيل؟",
        "حول 3 أوسق إلى kg",
        "والفرسخ ثلاثة أميال، والميل أربعة آلاف ذراع، والذراع أربع وعشرون إصبعا. ميلان وثلثا فرسخ تساوي كم ذراعا؟",
    ] {
        assert!(mathe::phys::answer_id(q, Lang::Ar).is_none(), "{q}");
        assert!(mathe::heritage::answer(q, Lang::Ar).or_else(|| mathe::measures::answer(q, Lang::Ar)).is_some(), "{q}");
    }
    for q in ["احسب ميل المستقيم", "un solide de masse m = 2 kg glisse à v = 3 m/s. Calculer Ec", "حل المعادلة x^2 - 5x + 6 = 0"] {
        assert!(mathe::measures::answer(q, Lang::Ar).is_none(), "{q}");
        assert!(mathe::heritage::answer(q, Lang::Ar).is_none(), "{q}");
    }
}

/// ln equations (bac LO 2023): the domain is that of each logarithm, not of the merged one, and
/// roots outside it are rejected (ln(-5) + ln(2) = ln(-10) holds only in ℂ).
#[test]
fn ln_equations_reject_roots_outside_the_domain() {
    use mathe::steps::Lang;
    let plain = |s: &str| s.replace(['\u{2066}', '\u{2069}'], "");
    for (q, want) in [
        ("solve ln(x-3)+ln(x+4)=ln(4x-2)", "S = {5}"),
        ("solve ln(x-3)=ln(4x-2)", "S = ∅"),
        ("solve ln(x)+ln(x-1)=ln(6)", "S = {3}"),
        ("solve ln(x-3)+ln(x+4)=0", "S = {(-1 + √53)/2}"),
        ("solve ln(x)^2-3ln(x)-10=0", "S = {1/e^2 ; e^5}"),
        ("solve e^(2x)-3e^x-10=0", "S = {ln(5)}"),
    ] {
        let w = mathe::run(q, Lang::Fr).unwrap();
        assert_eq!(plain(&w.answer), want, "{q}");
        assert!(w.verified, "{q}");
    }
}

/// Every quiz family produces questions (the parser refuses some spacing: generators must
/// still write formulas it reads).
#[test]
fn every_quiz_family_produces_questions() {
    use mathe::{quiz, Lang};
    let fams = [
        "derivatives", "limits", "study", "lnexp", "equations", "integrals", "ode", "sequences", "complex", "transformations", "arithmetic",
        "probability", "matrices", "geometry", "conics", "heritage", "measures",
    ];
    for f in fams {
        let ok = (1..31).filter(|&s| quiz::quiz(f, s, Lang::Fr).is_ok()).count();
        assert!(ok >= 24, "{f}: only {ok}/30 seeds give a question");
    }
}
