#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExprContext {
    pub is_lvalue: bool,
    pub statement_start: bool,
}
