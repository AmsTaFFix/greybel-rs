mod base_manifest;
mod diagnostics;
mod paths;
mod profile;
mod syntax;
mod types;
mod variables;

pub use base_manifest::BaseManifest;
pub use diagnostics::DiagnosticSettings;
pub use paths::ManifestPathError;
pub use profile::ProfileError;
pub use syntax::SyntaxSettings;
use typecast_core::ValidatedDecode;
use typecast_json::JsonReader;
use typedef_core::Validation;
#[cfg(feature = "runtime")]
pub use types::StreamingMode;
pub use types::{
    BuildMode, BuildSettings, BuildSettingsOverlay, DeploySettings, DiagnosticCode,
    DiagnosticLevel, Feature, Format, Indentation, InstallerSettings, LineLimits, ListFormat,
    Manifest, ManifestOverlay, MultilineStringStyle, Profile, RunSettings, RunSettingsOverlay,
    RunUser, SourceSettings, SourceSettingsOverlay, SyntaxFeature, VariableSettings,
};
pub use variables::VariableFile;

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes())
            .with_validation(true)
            .with_unknown_field_rejection(true);
        let mut manifest = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;
        manifest.normalize();

        Ok(manifest)
    }

    pub fn normalize(&mut self) {
        self.source.normalize();
        self.build.output_name = self
            .build
            .output_name
            .take()
            .filter(|name| !name.trim().is_empty());
    }
}

impl SourceSettings {
    pub fn normalize(&mut self) {
        self.extensions = self
            .extensions
            .iter()
            .map(|extension| extension.trim().trim_start_matches('.').to_owned())
            .filter(|extension| !extension.is_empty())
            .collect();
    }

    #[must_use]
    pub fn diagnostic_settings(&self) -> DiagnosticSettings<'_> {
        DiagnosticSettings::new(&self.diagnostics)
    }

    #[must_use]
    pub fn syntax_settings(&self) -> SyntaxSettings<'_> {
        SyntaxSettings::new(&self.syntax)
    }

    #[must_use]
    pub fn diagnostic_options(&self) -> greybel_type_analyzer::DiagnosticOptions {
        self.diagnostic_settings().options()
    }
}
