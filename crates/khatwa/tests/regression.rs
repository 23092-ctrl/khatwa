//! Regression suite: one step (line before → line after) per row, with the verdict the exact
//! engine must give. Categories follow what a bac student writes.

use khatwa::analyze::analyze;
use khatwa::check::{Verdict, Warn};

const V: &str = "valid";
const X: &str = "invalid";
const LOST: &str = "lost";
const GAINED: &str = "gained";
const CANT: &str = "cant";

/// The verdict on the second line, through the same analysis the app runs. "cant" also covers
/// a first line the engine cannot read.
fn verdict(before: &str, after: &str) -> &'static str {
    let r = analyze(&[before, after]);
    if r.lines.iter().any(|l| l.verdict == Verdict::CantCheck) {
        return CANT;
    }
    match r.lines[1].verdict {
        Verdict::Valid => V,
        Verdict::Invalid => X,
        Verdict::ValidWarning(Warn::LostSolutions) => LOST,
        Verdict::ValidWarning(Warn::GainedSolutions) => GAINED,
        Verdict::CantCheck => CANT,
        Verdict::Start => "start",
    }
}

fn run(cases: &[(&str, &str, &str)]) {
    let mut bad = vec![];
    for &(b, a, want) in cases {
        let got = verdict(b, a);
        if got != want {
            bad.push(format!("{b}  →  {a}: want {want}, got {got}"));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn regression_linear_equations() {
    run(&[
        ("3(x-2)=10", "3x-6=10", V),
        ("3(x-2)=10", "3x-2=10", X),
        ("5x+7=2x+19", "3x=12", V),
        ("5x+7=2x+19", "5x-2x=19+7", X),
        ("2x-9=7", "2x=16", V),
        ("2x-9=7", "2x=-2", X),
        ("4x=28", "x=7", V),
        ("4x=28", "x=24", X),
        ("-x=5", "x=-5", V),
        ("-x=5", "x=5", X),
        ("x/3=4", "x=12", V),
        ("x/3=4", "x=4/3", X),
        ("3x-6=10", "10=3x-6", V),
        ("2(x+4)=3x-1", "8+1=3x-2x", V),
        ("0.5x+1=2", "x+2=4", V),
        ("1,5x=3", "x=2", V),
    ]);
}

#[test]
fn regression_fractions() {
    run(&[
        ("x/2+x/3=5", "5x/6=5", V),
        ("x/2+x/3=5", "2x/5=5", X),
        ("1/x+1/2", "=(x+2)/(2x)", V),
        ("1/x+1/2", "=2/(x+2)", X),
        ("2/3+1/4", "=11/12", V),
        ("2/3+1/4", "=3/7", X),
        ("(x+1)/2=3", "x+1=6", V),
        ("(x+1)/2=3", "x+1=3/2", X),
    ]);
}

#[test]
fn regression_quadratics_and_factoring() {
    run(&[
        ("x^2-5x+6=0", "(x-2)(x-3)=0", V),
        ("x^2-5x+6=0", "(x+2)(x-3)=0", X),
        ("(x+3)^2=25", "x^2+6x+9=25", V),
        ("(x+3)^2=25", "x^2+9=25", X),
        ("(x-4)^2=0", "x^2-16=0", X),
        ("x^2=4", "x=2 or x=-2", V),
        ("x^2-9", "=(x-3)(x+3)", V),
        ("x^2-9", "=(x-3)^2", X),
        ("2x^2+3x-2=0", "(2x-1)(x+2)=0", V),
    ]);
}

#[test]
fn regression_lost_and_gained_solutions() {
    run(&[
        // Dividing by x loses x = 0: allowed, with a warning.
        ("x^2=4x", "x=4", LOST),
        // An incomplete answer is the same: valid as far as it goes, with a warning.
        ("x^2=4", "x=2", LOST),
        // Squaring adds solutions.
        ("x=3", "x^2=9", GAINED),
        ("sqrt(x+2)=x", "x+2=x^2", GAINED),
        // Leaving the domain of the line before.
        ("(x^2-1)/(x-1)=2", "x+1=2", GAINED),
        ("ln(x)+ln(x-1)=ln(2)", "ln(x^2-x)=ln(2)", GAINED),
        // Simplifying inside the domain keeps the solutions.
        ("(x^2-1)/(x-1)=3", "x+1=3", V),
    ]);
}

#[test]
fn regression_exponents_roots_logs() {
    run(&[
        ("x^3*x^4", "=x^7", V),
        ("x^3*x^4", "=x^12", X),
        ("(x^2)^5", "=x^10", V),
        ("(x^2)^5", "=x^7", X),
        ("sqrt(36+64)", "=10", V),
        ("sqrt(36+64)", "=14", X),
        ("e^(2x)=e", "2x=1", V),
        ("e^(2x)=e", "2x=0", X),
        ("ln(x)=1", "x=e", V),
        ("ln(x^2)", "=2ln(x)", V),
    ]);
}

#[test]
fn regression_derivatives() {
    run(&[
        ("f(x)=x^3", "f'(x)=3x^2", V),
        ("f(x)=x^3", "f'(x)=3x^3", X),
        ("f(x)=(3x-1)^4", "f'(x)=12(3x-1)^3", V),
        ("f(x)=(3x-1)^4", "f'(x)=4(3x-1)^3", X),
        ("f(x)=xe^x", "f'(x)=e^x+xe^x", V),
        ("f(x)=xe^x", "f'(x)=e^x", X),
        ("f(x)=ln(x-5)", "f'(x)=1/(x-5)", V),
        ("f(x)=ln(x-5)", "f'(x)=1/x", X),
        ("f(x)=sin(5x)", "f'(x)=5cos(5x)", V),
        ("f(x)=sin(5x)", "f'(x)=cos(5x)", X),
        ("f(x)=(x+1)/(x-1)", "f'(x)=-2/(x-1)^2", V),
        ("f(x)=(x+1)/(x-1)", "f'(x)=2/(x-1)^2", X),
    ]);
}

#[test]
fn regression_notation_and_unsupported() {
    run(&[
        ("3×(x−2) = 10", "3x − 6 = 10", V),
        ("x² + 2x + 1", "= (x + 1)²", V),
        ("6 ÷ 2 · x = 9", "3x = 9", V),
        // Unreadable lines are never called wrong.
        ("3x=12", "3x +* 2", CANT),
        ("x/0=1", "x=1", CANT),
    ]);
}

#[test]
fn regression_large_expression_is_checked_quickly() {
    let t = std::time::Instant::now();
    assert_eq!(verdict("(x+1)^6", "=x^6+6x^5+15x^4+20x^3+15x^2+6x+1"), V);
    assert_eq!(verdict("(x+1)^6", "=x^6+6x^5+15x^4+20x^3+15x^2+6x+2"), X);
    assert!(t.elapsed().as_millis() < 2000, "{:?}", t.elapsed());
}

#[test]
fn regression_mandatory_acceptance_case() {
    // Original problem 3(x − 2) = 10; the mistake is on line 2; lines 3 and 4 follow from it.
    let r = analyze(&["3(x-2)=10", "3x-2=10", "3x=12", "x=4"]);
    assert_eq!(r.first_wrong, Some(1));
    assert!(r.lines[2].carried && r.lines[3].carried);
    assert!(r.later_errors.is_empty());
    assert_eq!(r.final_ok, Some(false));
    assert_eq!(khatwa::diagnose::diagnose("3(x-2)=10", "3x-2=10").map(|d| d.0), Some(khatwa::labels::Label::DistribFirst));
}
