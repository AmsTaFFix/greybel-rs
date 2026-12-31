mod decision;
mod hit_condition;

use std::collections::BTreeMap;

pub(crate) use decision::BreakpointAction;
use greybel_interpreter::StopLineIndex;
use hit_condition::HitCondition;

use crate::protocol::{Breakpoint, BreakpointCount, BreakpointReport, SourceBreakpoint};

#[derive(Debug, Default)]
pub(crate) struct BreakpointTable {
    files: BTreeMap<String, Vec<BreakpointRule>>,
    stop_lines: Option<StopLineIndex>,
}

#[derive(Debug, Clone)]
struct BreakpointRule {
    request_line: u32,
    line: Option<u32>,
    condition: Option<String>,
    hit_condition: Option<HitCondition>,
    log_message: Option<String>,
    reach_count: u32,
    hits: u32,
}

impl BreakpointTable {
    pub(crate) fn set(&mut self, uri: String, breakpoints: &[SourceBreakpoint]) -> Vec<Breakpoint> {
        let mut rules = Vec::new();
        let set = breakpoints
            .iter()
            .map(|breakpoint| {
                let hit_condition = breakpoint.hit_condition.as_deref().map(HitCondition::parse);
                let rejection = if breakpoint.line == 0 {
                    Some("line numbers start at 1".to_owned())
                } else if let Some(Err(message)) = &hit_condition {
                    Some(message.to_string())
                } else {
                    None
                };

                if let Some(message) = rejection {
                    return Breakpoint {
                        line: breakpoint.line,
                        verified: false,
                        message: Some(message),
                        request_line: None,
                    };
                }

                let mut rule = BreakpointRule {
                    request_line: breakpoint.line,
                    line: Some(breakpoint.line),
                    condition: breakpoint
                        .condition
                        .clone()
                        .filter(|condition| !condition.trim().is_empty()),
                    hit_condition: hit_condition.and_then(Result::ok),
                    log_message: breakpoint
                        .log_message
                        .clone()
                        .filter(|message| !message.is_empty()),
                    reach_count: 0,
                    hits: 0,
                };
                let response = match &self.stop_lines {
                    Some(stop_lines) => rule.resolve(&uri, stop_lines),
                    None => Breakpoint {
                        line: breakpoint.line,
                        verified: true,
                        message: None,
                        request_line: None,
                    },
                };

                rules.push(rule);

                response
            })
            .collect();

        if rules.is_empty() {
            self.files.remove(&uri);
        } else {
            self.files.insert(uri, rules);
        }

        set
    }

    pub(crate) fn attach(&mut self, stop_lines: StopLineIndex) -> Vec<(String, Vec<Breakpoint>)> {
        let resolutions = self
            .files
            .iter_mut()
            .map(|(uri, rules)| {
                let breakpoints = rules
                    .iter_mut()
                    .map(|rule| rule.resolve(uri, &stop_lines))
                    .collect();

                (uri.clone(), breakpoints)
            })
            .collect();

        self.stop_lines = Some(stop_lines);

        resolutions
    }

    pub(crate) fn detach(&mut self) {
        self.stop_lines = None;

        for rule in self.files.values_mut().flatten() {
            rule.line = Some(rule.request_line);
        }
    }

    pub(crate) fn uris(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    pub(crate) fn lines(&self, uri: &str) -> Vec<u32> {
        self.files
            .get(uri)
            .map(|rules| rules.iter().filter_map(|rule| rule.line).collect())
            .unwrap_or_default()
    }

    #[cfg(feature = "game")]
    pub(crate) fn all_lines(&self) -> impl Iterator<Item = (&str, u32)> {
        self.files.iter().flat_map(|(uri, rules)| {
            rules
                .iter()
                .filter_map(move |rule| Some((uri.as_str(), rule.line?)))
        })
    }

    pub(crate) fn reset_hits(&mut self) {
        for rule in self.files.values_mut().flatten() {
            rule.reach_count = 0;
            rule.hits = 0;
        }
    }

    pub(crate) fn report(&self) -> Vec<BreakpointReport<'static>> {
        self.files
            .iter()
            .map(|(uri, rules)| BreakpointReport {
                uri: uri.clone().into(),
                breakpoints: rules
                    .iter()
                    .filter(|rule| rule.line.is_some())
                    .map(|rule| BreakpointCount {
                        request_line: rule.request_line,
                        reach_count: rule.reach_count,
                        hit_count: rule.hits,
                    })
                    .collect::<Vec<_>>()
                    .into(),
            })
            .collect()
    }

    fn rule(&self, uri: &str, line: u32) -> Option<&BreakpointRule> {
        self.files
            .get(uri)?
            .iter()
            .find(|rule| rule.line == Some(line))
    }

    fn count_reach(&mut self, uri: &str, line: u32) {
        if let Some(rule) = self.rule_mut(uri, line) {
            rule.reach_count += 1;
        }
    }

    fn count_hit(&mut self, uri: &str, line: u32) -> u32 {
        let Some(rule) = self.rule_mut(uri, line) else {
            return 0;
        };

        rule.hits += 1;

        rule.hits
    }

    fn rule_mut(&mut self, uri: &str, line: u32) -> Option<&mut BreakpointRule> {
        self.files
            .get_mut(uri)?
            .iter_mut()
            .find(|rule| rule.line == Some(line))
    }
}

impl BreakpointRule {
    fn resolve(&mut self, uri: &str, stop_lines: &StopLineIndex) -> Breakpoint {
        self.line = stop_lines.resolve(uri, self.request_line);

        let message = match self.line {
            Some(_) => None,
            None if stop_lines.has_file(uri) => {
                Some("no statement starts on this line or a later line".to_owned())
            }
            None => Some("the program doesn't run this file".to_owned()),
        };

        Breakpoint {
            line: self.line.unwrap_or(self.request_line),
            verified: self.line.is_some(),
            message,
            request_line: Some(self.request_line),
        }
    }
}
