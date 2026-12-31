use std::time::Duration;

use greybel_interpreter::Profile;

use super::{CallMeasurement, FunctionProfile, LineProfile, ProfileReport, SourceLocation};

impl From<Profile> for ProfileReport<'static> {
    fn from(profile: Profile) -> Self {
        let functions = profile
            .functions
            .into_iter()
            .map(|function| FunctionProfile {
                name: function.name,
                location: function.location.as_ref().map(SourceLocation::from),
                calls: function.calls,
                last_call_microseconds: function.last_call.to_microseconds(),
                total_microseconds: function.total.to_microseconds(),
                self_microseconds: function.self_time.to_microseconds(),
                wait_microseconds: function.wait_time.to_microseconds(),
                after_first_output: function.after_first_output.map(|totals| CallMeasurement {
                    calls: totals.calls,
                    total_microseconds: totals.total.to_microseconds(),
                    self_microseconds: totals.self_time.to_microseconds(),
                    wait_microseconds: totals.wait_time.to_microseconds(),
                }),
            })
            .collect::<Vec<_>>();

        let lines = profile
            .lines
            .into_iter()
            .map(|line| LineProfile {
                uri: line.location.uri.to_string(),
                line: line.location.line,
                hits: line.hits,
                self_microseconds: line.self_time.to_microseconds(),
            })
            .collect::<Vec<_>>();

        Self {
            functions: functions.into(),
            lines: (!lines.is_empty()).then(|| lines.into()),
        }
    }
}

trait MicrosecondConversion {
    fn to_microseconds(self) -> u64;
}

impl MicrosecondConversion for Duration {
    fn to_microseconds(self) -> u64 {
        u64::try_from(self.as_micros()).unwrap_or(u64::MAX)
    }
}
