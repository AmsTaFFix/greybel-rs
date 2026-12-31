use std::fmt::Write as _;

mod assets;
mod binary;
#[cfg(feature = "game")]
mod game;
mod mock;

#[cfg(feature = "game")]
pub(crate) use game::GameProgram;
pub(crate) use mock::MockProgram;
pub use mock::PLAYER_USER;

use crate::protocol::EvaluationFailure;

pub(crate) struct EvaluatedText {
    pub text: String,
    pub type_name: String,
}

impl EvaluatedText {
    fn log_text(&self) -> String {
        if self.type_name != "string" {
            return self.text.clone();
        }

        self.text
            .strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .map_or_else(|| self.text.clone(), |text| text.replace("\"\"", "\""))
    }
}

pub(crate) trait Evaluator {
    async fn evaluate_text(
        &mut self,
        code: &str,
    ) -> Result<Option<EvaluatedText>, EvaluationFailure>;

    async fn interpolate(&mut self, message: &str) -> String {
        let mut text = String::new();
        let mut remainder = message;

        while let Some(start) = remainder.find(['{', '}']) {
            text.push_str(&remainder[..start]);

            let brace = &remainder[start..];

            if brace.starts_with("{{") || brace.starts_with("}}") {
                text.push_str(&brace[..1]);
                remainder = &brace[2..];
                continue;
            }

            let Some(end) = brace.find('}').filter(|_| brace.starts_with('{')) else {
                text.push_str(&brace[..1]);
                remainder = &brace[1..];
                continue;
            };
            let expression = &brace[1..end];

            match self.evaluate_text(expression).await {
                Ok(Some(value)) => text.push_str(&value.log_text()),
                Ok(None) => text.push_str("null"),
                Err(failure) => {
                    let _ = write!(text, "{{error: {failure}}}");
                }
            }

            remainder = &brace[end + 1..];
        }

        text.push_str(remainder);

        text
    }
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
