use std::collections::HashMap;

use greybel_core::{Ast, ColumnSettings, NodeKind, Position, Span};
use greybel_documents::{SourceFile, Uri};

use super::{Hover, HoverKind};
use crate::analyzer::Analyzer;
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::model::Documentation;

/// `#envar` and `#if` read the project's variables when the code is built; the analysis uses the same values.
impl<'w> Analyzer<'w> {
    pub(crate) fn envar_hover(self, uri: &Uri, position: Position) -> Option<Hover> {
        let (file, ast, offset) = self.locate(uri, position)?;
        let (name, span) = Self::find_envar_names(ast)
            .into_iter()
            .find(|(_, span)| span.start <= offset && offset <= span.end)?;
        let environment = self.read_environment(file);
        let description = match environment.get(&name) {
            Some(value) => format!(
                "The project's build sets `{name}` to \"{value}\"; the build writes that text here."
            ),
            None => format!(
                "The project doesn't set `{name}`, so the build writes null here. {}",
                Self::format_setting_hint(&name)
            ),
        };

        Some(Hover {
            range: ast.lines().range(span, ColumnSettings::default()),
            text: match environment.get(&name) {
                Some(value) => format!("#envar {name} = \"{value}\""),
                None => format!("#envar {name} (not set)"),
            },
            kind: HoverKind::Sentence,
            documentation: Some(Documentation {
                description: Some(description),
                ..Documentation::default()
            }),
        })
    }

    pub(crate) fn collect_environment_diagnostics(
        self,
        file: SourceFile,
        ast: &Ast,
    ) -> Vec<Diagnostic> {
        let environment = self.read_environment(file);
        let lines = ast.lines();
        let mut diagnostics = Vec::new();

        for site in &ast.env_conditions {
            if let Some(span) = site.inactive_span.filter(|span| span.end > span.start) {
                let state = if site.is_truthy { "set" } else { "not set" };

                diagnostics.push(Diagnostic::new(
                    DiagnosticKind::InactiveCode,
                    lines,
                    span,
                    format!(
                        "Inactive: `{}` is {state} for this project, so the build omits this code.",
                        site.name
                    ),
                ));
            }

            if !environment.contains_key(&site.name) {
                diagnostics.push(Self::create_unknown_diagnostic(
                    ast,
                    &site.name,
                    site.name_span,
                ));
            }
        }

        for (name, span) in Self::find_envar_names(ast) {
            if !environment.contains_key(&name) {
                diagnostics.push(Self::create_unknown_diagnostic(ast, &name, span));
            }
        }

        diagnostics
    }

    fn create_unknown_diagnostic(ast: &Ast, name: &str, span: Span) -> Diagnostic {
        Diagnostic::new(
            DiagnosticKind::UnknownEnvar,
            ast.lines(),
            span,
            format!(
                "The project doesn't set `{name}`. {}",
                Self::format_setting_hint(name)
            ),
        )
    }

    fn format_setting_hint(name: &str) -> String {
        format!(
            "Set it in `build.variables.values` of greybel.json, as in `\"variables\": {{\"values\": {{\"{name}\": \
             \"1\"}}}}`, or as a `{name}=1` line in a file of `build.variables.files` (default `.env`)."
        )
    }

    fn read_environment(self, file: SourceFile) -> &'w HashMap<String, String> {
        let db = self.workspace().db();

        &file.project(db).options(db).parser.environment
    }

    fn find_envar_names(ast: &Ast) -> Vec<(String, Span)> {
        ast.nodes()
            .iter()
            .filter_map(|(_, node)| match &node.kind {
                NodeKind::Envar(envar) => Some((
                    envar.name.read(ast.source()).into_owned(),
                    envar.name.span(),
                )),
                _ => None,
            })
            .collect()
    }
}
