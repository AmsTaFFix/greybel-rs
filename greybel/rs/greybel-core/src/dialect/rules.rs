use super::{SyntaxFeatures, Version};
use crate::lexer::{Keyword, Punct};
use crate::parser::{InfixRule, KeywordStatement, PrecedenceTable, PrefixRule, RuleTableSet};

pub(crate) struct RuleTable {
    pub keywords: &'static [&'static [Keyword]],
    pub punctuators: &'static [&'static [Punct]],
    pub statements: RuleTableSet<dyn KeywordStatement>,
    pub prefix: RuleTableSet<dyn PrefixRule>,
    pub infix: RuleTableSet<dyn InfixRule>,
    pub precedence: fn(Version) -> PrecedenceTable,
    pub lexer: LexerRuleTable,
    pub relaxed_separators: bool,
    pub parameter_defaults: ParameterDefaultPolicy,
    pub shorthand_loops: bool,
    /// Grey Hack's per-function open-block check (`Parser.CheckForOpenBackpatches`).
    pub per_function_open_block_check: bool,
    pub trailing_call_comma: bool,
    pub functions_in_shorthand_if: bool,
    pub multiline_strings: MultilineStringPolicy,
    pub features: SyntaxFeatures,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParameterDefaultPolicy {
    Literals,
    /// Grey Hack's `Parser.ParseFunction` rejects defaults evaluated to temporaries (`ValTemp`) and stores `@`
    /// references unevaluated (`ValVar`).
    ParenthesizedLiterals,
    /// Non-literal defaults run at the start of each call that omits the argument or passes `null`.
    Expression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MultilineStringPolicy {
    Always,
    /// A line break terminates an unclosed string, as in Grey Hack 0.9.7373 and later.
    Forbidden,
    ByVersion,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LexerRuleTable {
    pub block_comments: bool,
    pub commented_directives: bool,
    pub hash_identifiers: bool,
}
