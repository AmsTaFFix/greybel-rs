use super::greybel::LEXER;
use super::rules::{LexerRuleTable, MultilineStringPolicy, ParameterDefaultPolicy, RuleTable};
use super::{SyntaxFeatures, Version};
use crate::lexer::{self, keyword, punct};
use crate::syntax::Core;
use crate::syntax::greybel::GreybelRuleTable;
use crate::syntax::greyscript::GreyScriptRuleTable;

pub(super) const RULES: RuleTable = RuleTable {
    keywords: &[
        keyword::KEYWORDS,
        lexer::greybel::KEYWORDS,
        lexer::greyscript::KEYWORDS,
    ],
    punctuators: &[
        punct::PUNCTUATORS,
        punct::COMPOUND_ASSIGNMENTS,
        lexer::greybel::PUNCTUATORS,
    ],
    statements: &[
        Core::STATEMENTS,
        GreybelRuleTable::STATEMENTS,
        GreyScriptRuleTable::STATEMENTS,
    ],
    prefix: &[Core::PREFIX, GreybelRuleTable::PREFIX],
    infix: &[Core::INFIX, GreybelRuleTable::INFIX],
    precedence: Version::greybel_precedence,
    lexer: LEXER,
    relaxed_separators: true,
    parameter_defaults: ParameterDefaultPolicy::Expression,
    shorthand_loops: true,
    per_function_open_block_check: true,
    trailing_call_comma: true,
    functions_in_shorthand_if: true,
    multiline_strings: MultilineStringPolicy::Always,
    features: SyntaxFeatures::ALL,
};

pub(super) const STRICT_RULES: RuleTable = RuleTable {
    keywords: &[keyword::KEYWORDS, lexer::greyscript::KEYWORDS],
    punctuators: &[punct::PUNCTUATORS],
    statements: &[Core::STATEMENTS, GreyScriptRuleTable::STATEMENTS],
    prefix: &[Core::PREFIX],
    infix: &[Core::INFIX],
    precedence: Version::precedence,
    lexer: LexerRuleTable {
        block_comments: false,
        commented_directives: false,
        hash_identifiers: false,
    },
    relaxed_separators: false,
    parameter_defaults: ParameterDefaultPolicy::ParenthesizedLiterals,
    shorthand_loops: false,
    per_function_open_block_check: true,
    trailing_call_comma: false,
    functions_in_shorthand_if: false,
    multiline_strings: MultilineStringPolicy::Forbidden,
    features: SyntaxFeatures::NONE,
};
