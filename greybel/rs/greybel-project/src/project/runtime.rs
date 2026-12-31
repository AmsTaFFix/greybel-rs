use greybel_documents::Uri;
use greybel_runtime::protocol::{
    AssetSettings, Environment, Feature as LaunchedFeature, Launch,
    MultilineStringStyle as LaunchedStyle, PackEntry, PackSettings, RunUser as LaunchedUser,
    StreamingMode as LaunchedStreamingMode,
};

use crate::manifest::{Feature, MultilineStringStyle, RunUser, StreamingMode};
use crate::project::Project;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchTarget {
    Simulation,
    Game { port: u16 },
}

impl Project {
    #[must_use]
    pub fn launch(&self, entry: &Uri, target: LaunchTarget, debug: bool) -> Launch<'static> {
        let run = &self.manifest.run;
        let environment = match target {
            LaunchTarget::Simulation => Environment::Mock {
                seed: run.seed.clone(),
                memory_limit: run.memory_limit,
                user: Some(match run.user {
                    RunUser::User => LaunchedUser::User,
                    RunUser::Root => LaunchedUser::Root,
                }),
            },
            LaunchTarget::Game { port } => Environment::Game { port },
        };

        Launch {
            entry: entry.to_string().into(),
            root: self.root.as_ref().map(|root| root.to_string().into()),
            extensions: self.manifest.source.extensions.clone().into(),
            environment,
            debug,
            stop_on_entry: false,
            params: run.params.clone().into(),
            variables: self.run_variables.clone(),
            strict_mode: self.manifest.source.strict_mode,
            program_name: run.program_name.clone().into(),
            disabled_syntax: self
                .manifest
                .source
                .syntax_settings()
                .inactive_feature_names()
                .map(Into::into),
            multiline_strings: Some(match self.manifest.build.multiline_strings {
                MultilineStringStyle::Replace => LaunchedStyle::Replace,
                MultilineStringStyle::Concatenation => LaunchedStyle::Concatenation,
                MultilineStringStyle::Join => LaunchedStyle::Join,
            }),
            profile: None,
            game_capture: None,
            pausable: None,
            gui_reads: None,
            assets: self
                .asset_ingame_folder()
                .map(|ingame_folder| AssetSettings {
                    files: self.manifest.build.assets.files.clone(),
                    exclude: self.manifest.build.assets.exclude.clone(),
                    ingame_folder,
                    bundle_module: self
                        .manifest
                        .build
                        .assets
                        .bundle
                        .as_ref()
                        .map(|bundle| bundle.module.clone()),
                }),
            terminal_size: None,
            features: Some(
                run.features
                    .iter()
                    .map(|feature| match feature {
                        Feature::TerminalExtension => LaunchedFeature::TerminalExtension,
                    })
                    .collect::<Vec<_>>()
                    .into(),
            ),
            pack: self.launch_pack_settings(),
            streaming: (!run.streaming.is_empty()).then(|| {
                run.streaming
                    .iter()
                    .map(|mode| match mode {
                        StreamingMode::Ip => LaunchedStreamingMode::Ip,
                        StreamingMode::Url => LaunchedStreamingMode::Url,
                        StreamingMode::Email => LaunchedStreamingMode::Email,
                        StreamingMode::Bank => LaunchedStreamingMode::Bank,
                    })
                    .collect::<Vec<_>>()
                    .into()
            }),
            key_release_delay: Some(run.key_release_delay),
        }
    }

    fn launch_pack_settings(&self) -> Option<PackSettings> {
        if self.manifest.build.pack.is_empty() {
            return None;
        }

        Some(PackSettings {
            ingame_folder: self.asset_ingame_folder()?,
            entries: self
                .pack_selection(None)
                .entries
                .into_iter()
                .map(|entry| PackEntry {
                    files: entry.files,
                    palette: entry.palette,
                    output: entry.output,
                    module: entry.module,
                    level: entry.level,
                })
                .collect(),
        })
    }
}
