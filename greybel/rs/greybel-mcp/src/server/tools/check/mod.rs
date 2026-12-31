mod diagnosis;

use std::fmt::Write as _;

use diagnosis::{Diagnosis, Problem};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{ProgramSelection, RequestError, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum CheckError {
    #[error(transparent)]
    Request(#[from] RequestError),
}

into_tool_contents!(CheckError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckRequest {
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Lists hints too, such as a function local named like a global of another file or code `#if` omits;
    /// by default they are only counted.
    #[serde(default)]
    pub hints: bool,
}

#[tool_router(router = check_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Checks GreyScript code or a file and its imports for syntax errors and type-analyzer diagnostics, as in the language server."
    )]
    async fn check(
        &self,
        Parameters(params): Parameters<CheckRequest>,
    ) -> Result<String, CheckError> {
        let diagnosis = Diagnosis::new(params.source.into_source()?)?;
        let (problems, hints): (Vec<Problem>, Vec<Problem>) = diagnosis
            .problems()
            .into_iter()
            .partition(|problem| !problem.is_hint());
        let problem_list: Vec<&Problem> = problems
            .iter()
            .chain(hints.iter().filter(|_| params.hints))
            .collect();
        let mut text = if problem_list.is_empty() {
            "No problems found.".to_owned()
        } else {
            problem_list
                .iter()
                .map(|problem| problem.text())
                .collect::<Vec<_>>()
                .join("\n")
        };

        if !params.hints && !hints.is_empty() {
            let _ = write!(
                text,
                "\n{} hints omitted, such as function locals named like a global of another file; `hints: true` \
                 lists them.",
                hints.len()
            );
        }

        if let Some(environment) = diagnosis.environment() {
            text.push('\n');
            text.push_str(environment);
        }

        Ok(text)
    }
}
