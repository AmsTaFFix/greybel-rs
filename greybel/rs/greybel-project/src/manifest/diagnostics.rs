use std::collections::BTreeMap;

use greybel_type_analyzer::{DiagnosticKind, DiagnosticOptions, Severity};
use typedef_core::RecordKey;

use super::{DiagnosticCode, DiagnosticLevel};

#[derive(Debug, Clone, Copy)]
pub struct DiagnosticSettings<'l> {
    levels: &'l BTreeMap<DiagnosticCode, DiagnosticLevel>,
}

impl<'l> DiagnosticSettings<'l> {
    #[must_use]
    pub fn new(levels: &'l BTreeMap<DiagnosticCode, DiagnosticLevel>) -> Self {
        Self { levels }
    }

    #[must_use]
    pub fn options(&self) -> DiagnosticOptions {
        let mut options = DiagnosticOptions::default();

        for (code, &level) in self.levels {
            let kind = DiagnosticKind::from_code(code.as_key())
                .expect("greybel-project's tests check that the analyzer has every code");
            let severity = match level {
                DiagnosticLevel::Off => {
                    options.disabled_kinds.insert(kind);
                    continue;
                }
                DiagnosticLevel::Error => Severity::Error,
                DiagnosticLevel::Warning => Severity::Warning,
                DiagnosticLevel::Information => Severity::Information,
                DiagnosticLevel::Hint => Severity::Hint,
            };

            options.disabled_kinds.remove(&kind);
            options.severity_overrides.insert(kind, severity);
        }

        options
    }
}
