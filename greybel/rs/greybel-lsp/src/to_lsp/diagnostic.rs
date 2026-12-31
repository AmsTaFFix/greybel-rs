use gen_lsp_types as lsp;
use greybel_type_analyzer::{Diagnostic, DiagnosticKind, Severity};

use super::ToLsp;

const SOURCE: &str = "greybel";

impl ToLsp for Diagnostic {
    type Output = lsp::Diagnostic;

    fn to_lsp(&self) -> lsp::Diagnostic {
        lsp::Diagnostic {
            range: self.range.to_lsp(),
            severity: Some(self.severity.to_lsp()),
            code: Some(lsp::Code::String(self.kind.code().to_owned())),
            source: Some(SOURCE.to_owned()),
            message: lsp::Message::String(self.message.clone()),
            tags: self.kind.to_lsp().map(|tag| vec![tag]),
            ..lsp::Diagnostic::default()
        }
    }
}

pub(crate) struct DiagnosticOmission {
    pub(crate) range: lsp::Range,
    pub(crate) count: usize,
}

impl ToLsp for DiagnosticOmission {
    type Output = lsp::Diagnostic;

    fn to_lsp(&self) -> lsp::Diagnostic {
        let noun = if self.count == 1 {
            "problem"
        } else {
            "problems"
        };

        lsp::Diagnostic {
            range: self.range,
            severity: Some(lsp::DiagnosticSeverity::Information),
            source: Some(SOURCE.to_owned()),
            message: lsp::Message::String(format!("{} more {noun} in this file", self.count)),
            ..lsp::Diagnostic::default()
        }
    }
}

impl ToLsp for DiagnosticKind {
    type Output = Option<lsp::DiagnosticTag>;

    fn to_lsp(&self) -> Option<lsp::DiagnosticTag> {
        match self {
            DiagnosticKind::DeprecatedUse => Some(lsp::DiagnosticTag::Deprecated),
            DiagnosticKind::UnusedLocal
            | DiagnosticKind::UnusedParameter
            | DiagnosticKind::DeadCodeAfterTerminator
            | DiagnosticKind::InactiveCode => Some(lsp::DiagnosticTag::Unnecessary),
            _ => None,
        }
    }
}

impl ToLsp for Severity {
    type Output = lsp::DiagnosticSeverity;

    fn to_lsp(&self) -> lsp::DiagnosticSeverity {
        match self {
            Severity::Error => lsp::DiagnosticSeverity::Error,
            Severity::Warning => lsp::DiagnosticSeverity::Warning,
            Severity::Information => lsp::DiagnosticSeverity::Information,
            Severity::Hint => lsp::DiagnosticSeverity::Hint,
        }
    }
}
