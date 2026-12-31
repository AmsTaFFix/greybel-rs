use crate::position::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvConditionSite {
    pub name: String,
    pub name_span: Span,
    pub is_truthy: bool,
    /// The branch the condition excluded.
    pub inactive_span: Option<Span>,
}
