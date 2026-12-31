use super::ast::Node;
use super::emit::emit;
use super::error::PatternError;
use super::groups::{GroupTable, SlotTable};
use super::options::Options;
use super::parser;
use crate::RegexOptions;

#[derive(Debug)]
pub struct Pattern {
    pub source: String,
    pub groups: GroupTable,
    pub node: Node,
}

pub fn translate(pattern: &str, options: RegexOptions) -> Result<Pattern, PatternError> {
    let to_pattern_error = |reason| PatternError::new(pattern, reason);
    let options = Options::from(options);
    let slots = SlotTable::count(pattern, options).map_err(to_pattern_error)?;
    let node = parser::parse(pattern, options, &slots).map_err(to_pattern_error)?;
    let groups = GroupTable::new(&node, slots).map_err(to_pattern_error)?;
    let source = emit(&node, &groups, options.ignores_case).map_err(to_pattern_error)?;

    Ok(Pattern {
        source,
        groups,
        node,
    })
}

#[cfg(test)]
#[path = "tests/pattern.rs"]
mod tests;
