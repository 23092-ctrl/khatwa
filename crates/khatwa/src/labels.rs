//! The misconceptions KHATWA can name. `Other` means: the step is wrong, but not in a way the
//! model was taught; it is also what the model says when it is unsure.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Label {
    DistribFirst,
    SignMove,
    DivideOneTerm,
    SquareSum,
    SqrtSum,
    FracAdd,
    Exponent,
    CancelTerm,
    ChainRule,
    ProductRule,
    BasicDeriv,
    ArithSlip,
    Other,
}

pub const ALL: [Label; 13] = [
    Label::DistribFirst,
    Label::SignMove,
    Label::DivideOneTerm,
    Label::SquareSum,
    Label::SqrtSum,
    Label::FracAdd,
    Label::Exponent,
    Label::CancelTerm,
    Label::ChainRule,
    Label::ProductRule,
    Label::BasicDeriv,
    Label::ArithSlip,
    Label::Other,
];

impl Label {
    pub fn code(&self) -> &'static str {
        match self {
            Label::DistribFirst => "distrib_first",
            Label::SignMove => "sign_move",
            Label::DivideOneTerm => "divide_one_term",
            Label::SquareSum => "square_sum",
            Label::SqrtSum => "sqrt_sum",
            Label::FracAdd => "frac_add",
            Label::Exponent => "exponent",
            Label::CancelTerm => "cancel_term",
            Label::ChainRule => "chain_rule",
            Label::ProductRule => "product_rule",
            Label::BasicDeriv => "basic_deriv",
            Label::ArithSlip => "arith_slip",
            Label::Other => "other",
        }
    }

    pub fn from_code(c: &str) -> Option<Label> {
        ALL.iter().copied().find(|l| l.code() == c)
    }
}
