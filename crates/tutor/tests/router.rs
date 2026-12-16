use tutor::Router;
use tutor::slots::{bounds, fill};

#[test]
fn keywords_and_structure_pick_the_command() {
    let r = Router::default();
    for (q, want) in [
        ("Calcule la dérivée de x^2 ln x", "derive"),
        ("أعط مجال ثقة بمستوى 95% للنسبة علما أن f = 0.55 و n = 900", "confidence"),
        ("هل المصفوفة [5 1 ; -2 2] قابلة للقلب ؟", "matrix inv"),
        ("عين معادلة ديكارتية للمستقيم المار بـ A(3, 5) B(1, -5)", "line"),
        ("Résous l'équation (1 + i)z = 4 dans ℂ", "solvec"),
        ("A = [4 -3 ; -1 -3], compute A to the power n", "matrix pow"),
        ("On donne g définie sur ]0;+∞[ par g(x) = x ln x. Faites son étude.", "study"),
        ("Résoudre y'' + 4y = 0 sachant y(0) = 1", "ode"),
        ("Nature de l'application x' = x - y + 1 ; y' = x + y", "affine"),
        ("Trouver une fonction F dont la dérivée est 2x/(x^2 + 1)", "primitive"),
        ("7^927 ≡ ? [5]", "powmod"),
    ] {
        assert_eq!(r.route(q), Some(want), "{q}");
    }
}

#[test]
fn numbers_are_read_by_rules() {
    assert_eq!(bounds("intégrale de 0 à 1 de x e^x"), Some(("0".into(), "1".into())));
    assert_eq!(bounds("القيمة المتوسطة بين 1 و 3"), Some(("1".into(), "3".into())));
    assert_eq!(bounds("احسب ∫ من 1 إلى e للدالة 1/x"), Some(("1".into(), "e".into())));
    assert_eq!(bounds("moyenne sur l'intervalle [1;3]"), Some(("1".into(), "3".into())));
    let cases = [
        ("fluct", "fluct 100 0.25 0", "In a sample of 100 people the observed frequency is 0.25 while p = 0.3. Reject?", "fluct 0.3 100 0.25"),
        ("comb", "comb 12 16", "عدد التوفيقات لـ 12 من 16", "comb 16 12"),
        ("binom", "binom 8 2/5", "An experiment is repeated 8 times with success probability 2/5. Probability of exactly 2 successes?", "binom 8 2/5 2"),
        ("powmod", "factor 6", "What is 6^2677 modulo 7?", "powmod 6 2677 7"),
        ("dioph", "dioph x", "find all integer pairs (x, y) with 13x + 20y = 7", "dioph 13 20 7"),
        ("limit", "limit (3x^2+1)/(x^2-2) at -inf", "c koi la limite de (3x^2+1)/(x^2-2) a l'infini", "limit (3x^2+1)/(x^2-2) at +inf"),
        ("bary", "bary2 ; 341", "barycentre of A(1,2):2 ; B(3,4):-1 ; C(0,1):1", "bary A(1,2):2 ; B(3,4):-1 ; C(0,1):1"),
        ("matrix pow", "matrix pow [5 1 ; -2 2] 2", "Soit A = [5 1 ; -2 2]. Exprimer A^5", "matrix pow [5 1 ; -2 2] 5"),
    ];
    for (cmd, model, q, want) in cases {
        assert_eq!(fill(cmd, model, q).as_deref(), Some(want), "{q}");
    }
    // Not sure → no change.
    assert_eq!(fill("gcd", "gcd 1 2", "pgcd stp"), None);
}
