use greybel_builder::protocol::{
    AssetSettings, AutoCompile, Build, MultilineStringStyle as BuiltStyle, PackEntry, PackSettings,
    SplitSettings, TranspileMode, TranspileSettings,
};
use greybel_documents::Uri;

use crate::manifest::{BuildMode, Indentation, MultilineStringStyle};
use crate::project::Project;

impl Project {
    #[must_use]
    pub fn transpile_settings(&self) -> TranspileSettings {
        let manifest = &self.manifest;
        let build = &manifest.build;
        let mode = match build.mode {
            BuildMode::Default => TranspileMode::Default,
            BuildMode::Uglify => TranspileMode::Uglify {
                disable_literals_optimization: build.disable_literals_optimization,
                disable_namespaces_optimization: build.disable_namespaces_optimization,
            },
            BuildMode::Beautify => TranspileMode::Beautify {
                retain_parentheses: manifest.source.format.retain_parentheses,
                indentation_spaces: (manifest.source.format.indentation == Indentation::Whitespace)
                    .then_some(manifest.source.format.indentation_spaces),
            },
        };

        TranspileSettings {
            mode,
            obfuscation: build.obfuscation,
            strict_mode: manifest.source.strict_mode,
            variables: self.build_variables.clone(),
            name_exclusions: build.excluded_namespaces.clone(),
            syntax_exclusions: manifest.source.syntax_settings().inactive_feature_names(),
            multiline_strings: Some(match build.multiline_strings {
                MultilineStringStyle::Replace => BuiltStyle::Replace,
                MultilineStringStyle::Concatenation => BuiltStyle::Concatenation,
                MultilineStringStyle::Join => BuiltStyle::Join,
            }),
        }
    }

    #[must_use]
    pub fn build(&self, entries: &[Uri], deploy_port: Option<u16>) -> Build<'static> {
        let build = &self.manifest.build;
        let allow_import = if deploy_port.is_some() {
            build.deploy.allow_import
        } else {
            build.installer.allow_import
        };

        Build {
            entries: entries
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .into(),
            root: self.root.as_ref().map(|root| root.to_string().into()),
            extensions: self.manifest.source.extensions.clone().into(),
            transpile: self.transpile_settings(),
            ingame_directory: build.ingame_directory.clone().into(),
            output_name: build.output_name.clone().map(Into::into),
            auto_compile: build.auto_compile.then_some(AutoCompile { allow_import }),
            installer_length: build.installer.active.then_some(build.installer.max_chars),
            deploy_port,
            split: build.split.active.then_some(SplitSettings {
                max_chars: build.split.max_chars,
            }),
            assets: self
                .asset_ingame_folder()
                .map(|ingame_folder| AssetSettings {
                    files: build.assets.files.clone(),
                    exclude: build.assets.exclude.clone(),
                    ingame_folder,
                    bundle_module: build
                        .assets
                        .bundle
                        .as_ref()
                        .map(|bundle| bundle.module.clone()),
                }),
            pack: self.pack_settings(),
        }
    }

    #[must_use]
    pub fn pack_settings(&self) -> Option<PackSettings> {
        let build = &self.manifest.build;

        if build.pack.is_empty() {
            return None;
        }

        Some(PackSettings {
            ingame_folder: self.asset_ingame_folder()?,
            entries: build
                .pack
                .iter()
                .map(|entry| PackEntry {
                    files: entry.files.clone(),
                    palette: entry.palette.clone(),
                    output: entry.output.clone(),
                    module: entry.module.clone(),
                    level: entry.level,
                })
                .collect(),
        })
    }
}
