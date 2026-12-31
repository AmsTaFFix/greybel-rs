mod ast;
mod cache;
mod capture;
mod class;
mod cursor;
mod emit;
mod error;
mod groups;
mod lookbehind;
mod options;
mod parser;
mod pattern;
mod replacement;

use std::borrow::Cow;

pub use error::PatternError;
use fancy_regex::{Captures, Regex, RegexBuilder};
use groups::GroupTable;
use lookbehind::LookbehindRegex;
use replacement::Replacement;

use super::{Match, RegexEngine, RegexError, RegexOptions};

const DEFAULT_BACKTRACK_LIMIT: usize = 1_000_000;

#[derive(Debug, Clone, Copy)]
pub struct NativeRegexEngine {
    backtrack_limit: usize,
}

impl NativeRegexEngine {
    #[must_use]
    pub const fn new(backtrack_limit: usize) -> Self {
        Self { backtrack_limit }
    }
}

impl Default for NativeRegexEngine {
    fn default() -> Self {
        Self::new(DEFAULT_BACKTRACK_LIMIT)
    }
}

impl RegexEngine for NativeRegexEngine {
    fn is_match(
        &self,
        input: &str,
        pattern: &str,
        options: RegexOptions,
    ) -> Result<bool, RegexError> {
        cache::find_or_compile(pattern, options, self.backtrack_limit)?.is_match(input)
    }

    fn matches(
        &self,
        input: &str,
        pattern: &str,
        options: RegexOptions,
    ) -> Result<Vec<Match>, RegexError> {
        cache::find_or_compile(pattern, options, self.backtrack_limit)?.matches(input)
    }

    fn split(
        &self,
        input: &str,
        pattern: &str,
        options: RegexOptions,
    ) -> Result<Vec<String>, RegexError> {
        cache::find_or_compile(pattern, options, self.backtrack_limit)?.split(input)
    }

    fn replace(
        &self,
        input: &str,
        pattern: &str,
        replacement: &str,
        options: RegexOptions,
    ) -> Result<String, RegexError> {
        cache::find_or_compile(pattern, options, self.backtrack_limit)?.replace(input, replacement)
    }
}

fn to_failure(error: &impl ToString) -> RegexError {
    RegexError::Failure(error.to_string())
}

fn to_match_error(error: &fancy_regex::Error) -> RegexError {
    match error {
        fancy_regex::Error::RuntimeError(_) => RegexError::Timeout,
        error => to_failure(error),
    }
}

fn to_compile_error(error: &fancy_regex::Error) -> RegexError {
    match error {
        fancy_regex::Error::CompileError(_) => RegexError::NativeLimit(error.to_string()),
        error => to_failure(error),
    }
}

enum Engine {
    Fancy(Regex),
    Lookbehind(LookbehindRegex),
}

struct CompiledRegex {
    engine: Engine,
    groups: GroupTable,
}

impl CompiledRegex {
    fn new(
        pattern: &str,
        options: RegexOptions,
        backtrack_limit: usize,
    ) -> Result<Self, RegexError> {
        let pattern::Pattern {
            source,
            groups,
            node,
        } = pattern::translate(pattern, options).map_err(|error| to_failure(&error))?;
        let engine = if LookbehindRegex::requires(&node) {
            Engine::Lookbehind(LookbehindRegex::new(node, backtrack_limit))
        } else {
            let regex = RegexBuilder::new(&source)
                .backtrack_limit(backtrack_limit)
                .build()
                .map_err(|error| to_compile_error(&error))?;

            Engine::Fancy(regex)
        };

        Ok(Self { engine, groups })
    }

    fn is_match(&self, input: &str) -> Result<bool, RegexError> {
        match &self.engine {
            Engine::Fancy(regex) => regex
                .is_match(input)
                .map_err(|error| to_match_error(&error)),
            Engine::Lookbehind(regex) => regex.is_match(input, &self.groups),
        }
    }

    fn matches(&self, input: &str) -> Result<Vec<Match>, RegexError> {
        let regex = match &self.engine {
            Engine::Fancy(regex) => regex,
            Engine::Lookbehind(regex) => {
                let mut index = 0;
                let mut last_start = 0;
                let mut results = Vec::new();

                for captures in regex.collect_captures(input, &self.groups)? {
                    let (start, end) = captures.span(0).expect("group 0 is the match");

                    index += input[last_start..start].encode_utf16().count();
                    last_start = start;
                    results.push(Match {
                        index,
                        value: input[start..end].to_owned(),
                    });
                }

                return Ok(results);
            }
        };
        let mut index = 0;
        let mut last_start = 0;

        regex
            .find_iter(input)
            .map(|regex_match| {
                let regex_match = regex_match.map_err(|error| to_match_error(&error))?;

                index += input[last_start..regex_match.start()]
                    .encode_utf16()
                    .count();
                last_start = regex_match.start();

                Ok(Match {
                    index,
                    value: regex_match.as_str().to_owned(),
                })
            })
            .collect()
    }

    fn split(&self, input: &str) -> Result<Vec<String>, RegexError> {
        let mut parts = Vec::new();
        let mut previous_end = 0;
        let regex = match &self.engine {
            Engine::Fancy(regex) => regex,
            Engine::Lookbehind(regex) => {
                for captures in regex.collect_captures(input, &self.groups)? {
                    let (start, end) = captures.span(0).expect("group 0 is the match");

                    parts.push(input[previous_end..start].to_owned());
                    parts.extend(
                        self.groups
                            .indices()
                            .filter_map(|index| captures.value(input, index))
                            .map(str::to_owned),
                    );
                    previous_end = end;
                }

                parts.push(input[previous_end..].to_owned());

                return Ok(parts);
            }
        };

        for captures in regex.captures_iter(input) {
            let captures = captures.map_err(|error| to_match_error(&error))?;
            let full_match = captures.get(0).expect("group 0 is the match");

            parts.push(input[previous_end..full_match.start()].to_owned());
            parts.extend(
                self.groups
                    .indices()
                    .filter_map(|index| captures.get(index))
                    .map(|group| group.as_str().to_owned()),
            );
            previous_end = full_match.end();
        }

        parts.push(input[previous_end..].to_owned());

        Ok(parts)
    }

    fn replace(&self, input: &str, replacement: &str) -> Result<String, RegexError> {
        let replacement = Replacement::new(replacement, &self.groups, input)
            .map_err(|error| to_failure(&error))?;
        let regex = match &self.engine {
            Engine::Fancy(regex) => regex,
            Engine::Lookbehind(regex) => {
                let mut output = String::new();
                let mut previous_end = 0;

                for captures in regex.collect_captures(input, &self.groups)? {
                    let (start, end) = captures.span(0).expect("group 0 is the match");

                    output.push_str(&input[previous_end..start]);
                    output.push_str(&replacement.expand_captures(&captures, input));
                    previous_end = end;
                }

                output.push_str(&input[previous_end..]);

                return Ok(output);
            }
        };
        let output = match replacement.template() {
            Some(template) => regex.try_replacen(input, 0, template),
            None => regex.try_replacen(input, 0, |captures: &Captures<'_>| {
                replacement.expand(captures, input)
            }),
        };

        output
            .map(Cow::into_owned)
            .map_err(|error| to_match_error(&error))
    }
}
