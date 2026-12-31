use std::collections::BTreeMap;

use greybel_documents::Uri;
use greybel_runtime::protocol::SourceBreakpoint;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{OptionalText, RequestError, SourceDocument};

/// A line to stop at.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct BreakpointRequest {
    /// File of the line; defaults to the debugged file.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// One-based line number.
    pub line: u32,
    /// Expression that must be true for the program to stop.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub condition: Option<String>,
    /// Which hits stop the program, counting those whose condition is true: `5`, `>= 5`, `== 5`, `> 5`, `< 5`,
    /// `<= 5` or `% 5` (every fifth).
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub hit_condition: Option<String>,
}

impl BreakpointRequest {
    pub fn group_by_file(
        requests: Vec<Self>,
        entry: &Uri,
    ) -> Result<BTreeMap<Uri, Vec<SourceBreakpoint>>, RequestError> {
        let mut breakpoints: BTreeMap<Uri, Vec<SourceBreakpoint>> = BTreeMap::new();

        for breakpoint in requests {
            let uri = match &breakpoint.path {
                Some(path) => SourceDocument::resolve_file_uri(path)?,
                None => entry.clone(),
            };

            breakpoints.entry(uri).or_default().push(SourceBreakpoint {
                line: breakpoint.line,
                condition: breakpoint.condition,
                hit_condition: breakpoint.hit_condition,
                log_message: None,
            });
        }

        Ok(breakpoints)
    }
}
