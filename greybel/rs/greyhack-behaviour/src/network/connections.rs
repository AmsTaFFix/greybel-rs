pub const FORBIDDEN_PARAM_TOKENS: &[&str] = &["[", "]", "//", ";", "\"", "{", "}", "(", ")", "\\"];

#[must_use]
pub fn find_forbidden_param_token(param: &str) -> Option<&'static str> {
    FORBIDDEN_PARAM_TOKENS
        .iter()
        .copied()
        .find(|forbidden| param.contains(forbidden))
}
