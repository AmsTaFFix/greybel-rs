use greybel_bundler::{
    AssetBundle, AssetError, AssetSelection, BuildError, BuildOptions, BuildOutput, BundleLayout,
    BundleModule, Installer, OutputFile, PackBundle, PackEntry, PackOverlay, PackSelection,
};
use greybel_deploy::DeployPlan;
use greybel_documents::{AsyncResourceProvider, PathResolution, Uri};
use greybel_transpiler::{TranspileError, TranspileOptions};

use crate::protocol::{
    AssetSettings, Build, BuildFailure, BuildResult, BuiltFile, SourceLocation, Transform,
};
use crate::{DeployObserver, SourceMapIndex};

pub struct BuildRun<'a> {
    message: &'a Build<'a>,
    observer: &'a dyn DeployObserver,
}

impl<'a> BuildRun<'a> {
    pub const fn new(message: &'a Build<'a>, observer: &'a dyn DeployObserver) -> Self {
        Self { message, observer }
    }

    pub async fn run<P: AsyncResourceProvider>(
        &self,
        files: impl FnOnce(PathResolution) -> P,
    ) -> Result<BuildResult, BuildFailure> {
        let message = self.message;
        let entries = message.entry_uris()?;
        let root = message.root_uri()?;
        let options = BuildOptions {
            transpile: TranspileOptions::from(&message.transpile),
            ingame_directory: message.ingame_directory.to_string(),
            output_name: message.output_name.as_ref().map(ToString::to_string),
            auto_compile: message.auto_compile.as_ref().map(|auto_compile| {
                greybel_bundler::AutoCompile {
                    allow_import: auto_compile.allow_import,
                }
            }),
            split: message
                .split
                .as_ref()
                .map(|split| greybel_bundler::SplitOptions {
                    max_chars: split.max_chars as usize,
                }),
        };
        let resolution = PathResolution::new(message.extensions.iter().map(ToString::to_string));
        let project_folder = root
            .clone()
            .or_else(|| entries.first().and_then(|entry| entry.dirname().ok()));
        let provider = files(match entries.first() {
            Some(entry) => resolution.with_base_folder(root.clone(), entry),
            None => resolution.with_folders(root.clone()),
        });
        let pack = Self::collect_pack(message, project_folder.as_ref(), &provider).await?;
        let (selection, bundle_module) =
            Self::select_assets(message, project_folder.as_ref(), &provider).await?;
        let mut overlay =
            PackOverlay::new(provider, pack.as_ref().unwrap_or(&PackBundle::default()));

        if let Some(module) = &bundle_module {
            overlay.insert(module.source.clone(), module.content.clone());
        }

        let output = match greybel_bundler::Build::new(options, &mut fastrand::Rng::new(), &entries)
            .run_async(&entries, &overlay)
            .await
        {
            Ok(output) => output,
            Err(error) => {
                let location = match &error {
                    BuildError::Transpile(TranspileError::Load(error)) => {
                        SourceLocation::from_syntax_error(error, &overlay).await
                    }
                    _ => None,
                };

                return Err(BuildFailure::Invalid {
                    message: error.to_string(),
                    location,
                });
            }
        };
        let assets = Self::collect_assets(
            selection,
            message,
            &output,
            pack.as_ref().zip(project_folder.as_ref()),
        )?;
        let installer = Self::create_installer(message, &output, assets.as_ref())?;

        let deploy = match message.deploy_port {
            Some(port) => {
                let plan = DeployPlan::from_output(&output, assets.clone())?
                    .with_title(root.as_ref(), entries.first());

                Some(self.observer.deploy(port, plan).await?)
            }
            None => None,
        };

        let built_assets =
            assets.map(|assets| Self::list_assets(&assets, &message.ingame_directory));

        let source_map_index = SourceMapIndex::from_build_output(&output).output_file();
        let size_violations = output
            .files
            .iter()
            .filter_map(OutputFile::size_violation)
            .collect::<Vec<_>>();

        Ok(BuildResult {
            root: output.root.to_string(),
            files: output
                .files
                .into_iter()
                .map(|file| BuiltFile {
                    path: file.path,
                    code: file.code,
                })
                .collect(),
            installer,
            source_map_index: Some(source_map_index),
            size_violations: Some(size_violations),
            split_parts: (output.split_parts > 0)
                .then_some(u32::try_from(output.split_parts).unwrap_or(u32::MAX)),
            assets: built_assets,
            modules: Self::list_modules(pack, bundle_module),
            deploy,
        })
    }
}

impl BuildRun<'_> {
    fn list_modules(
        pack: Option<PackBundle>,
        bundle_module: Option<BundleModule>,
    ) -> Option<Vec<BuiltFile>> {
        (pack.is_some() || bundle_module.is_some()).then(|| {
            pack.into_iter()
                .flat_map(|pack| pack.modules)
                .filter(|module| !module.is_current)
                .map(|module| BuiltFile {
                    path: module.path,
                    code: module.content,
                })
                .chain(
                    bundle_module
                        .filter(|module| !module.is_current)
                        .map(|module| BuiltFile {
                            path: module.path,
                            code: module.content,
                        }),
                )
                .collect()
        })
    }

    async fn collect_pack(
        message: &Build<'_>,
        project_folder: Option<&Uri>,
        provider: &impl AsyncResourceProvider,
    ) -> Result<Option<PackBundle>, BuildFailure> {
        let (Some(settings), Some(project_folder)) = (&message.pack, project_folder) else {
            return Ok(None);
        };
        let selection = PackSelection {
            entries: settings
                .entries
                .iter()
                .map(|entry| PackEntry {
                    files: entry.files.clone(),
                    palette: entry.palette.clone(),
                    output: entry.output.clone(),
                    module: entry.module.clone(),
                    level: entry.level,
                })
                .collect(),
        };

        selection
            .collect(project_folder, provider, &[])
            .await
            .map(Some)
            .map_err(|error| BuildFailure::create_invalid(error.to_string()))
    }

    async fn select_assets(
        message: &Build<'_>,
        project_folder: Option<&Uri>,
        provider: &impl AsyncResourceProvider,
    ) -> Result<(Option<AssetBundle>, Option<BundleModule>), BuildFailure> {
        let (Some(settings), Some(project_folder)) = (&message.assets, project_folder) else {
            return Ok((None, None));
        };
        let invalid = |error: AssetError| BuildFailure::create_invalid(error.to_string());
        let assets = AssetSelection::from(settings)
            .collect(project_folder, provider)
            .await
            .map_err(invalid)?;

        match &settings.bundle_module {
            Some(module) => {
                let layout = BundleLayout {
                    module: module.clone(),
                };
                let (bundle, module) = layout
                    .apply(&assets, project_folder, provider)
                    .await
                    .map_err(invalid)?;

                Ok((Some(bundle), Some(module)))
            }
            None => Ok((Some(assets), None)),
        }
    }

    fn collect_assets(
        mut assets: Option<AssetBundle>,
        message: &Build<'_>,
        output: &BuildOutput,
        pack: Option<(&PackBundle, &Uri)>,
    ) -> Result<Option<AssetBundle>, BuildFailure> {
        if let (Some((pack, project_folder)), Some(settings)) = (pack, &message.pack) {
            let bundle = assets.get_or_insert_with(|| AssetBundle {
                ingame_folder: settings.ingame_folder.trim_end_matches('/').to_owned(),
                project_key: AssetBundle::create_project_key(project_folder),
                files: Vec::new(),
            });

            for part in &pack.parts {
                if bundle.files.iter().any(|file| file.path == part.path) {
                    return Err(BuildFailure::create_invalid(format!(
                        "The build.pack upload file {} is also an asset; rename `output`.",
                        part.path
                    )));
                }
            }

            bundle.files.extend(pack.parts.iter().cloned());
        }

        assets
            .map(|bundle| bundle.check_collisions(output).map(|()| bundle))
            .transpose()
            .map_err(|error| BuildFailure::create_invalid(error.to_string()))
    }

    fn create_installer(
        message: &Build<'_>,
        output: &BuildOutput,
        assets: Option<&AssetBundle>,
    ) -> Result<Vec<BuiltFile>, BuildFailure> {
        let Some(max_chars) = message.installer_length else {
            return Ok(Vec::new());
        };
        let installer = Installer::new(output, max_chars as usize);
        let installer = match assets {
            Some(assets) => installer.with_assets(assets),
            None => installer,
        };

        Ok(installer
            .scripts()
            .map_err(|error| BuildFailure::create_invalid(error.to_string()))?
            .into_iter()
            .map(|script| BuiltFile {
                path: script.name,
                code: script.code,
            })
            .collect())
    }

    fn list_assets(assets: &AssetBundle, ingame_directory: &str) -> Vec<BuiltFile> {
        assets
            .files
            .iter()
            .map(|file| BuiltFile {
                path: assets.output_path(file, ingame_directory),
                code: file.content.clone(),
            })
            .collect()
    }
}

impl Build<'_> {
    pub(crate) fn entry_uris(&self) -> Result<Vec<Uri>, BuildFailure> {
        self.entries
            .iter()
            .map(|entry| Uri::parse(entry).map_err(BuildFailure::from_uri_error))
            .collect()
    }

    pub(crate) fn root_uri(&self) -> Result<Option<Uri>, BuildFailure> {
        self.root
            .as_deref()
            .map(|root| Uri::parse(root).map_err(BuildFailure::from_uri_error))
            .transpose()
    }
}

impl Transform<'_> {
    pub fn run(&self) -> Result<String, BuildFailure> {
        greybel_bundler::transform(&self.code, &TranspileOptions::from(&self.transpile))
            .map_err(|error| BuildFailure::create_invalid(error.to_string()))
    }
}

impl From<&AssetSettings> for AssetSelection {
    fn from(settings: &AssetSettings) -> Self {
        Self {
            files: settings.files.clone(),
            exclude: settings.exclude.clone(),
            ingame_folder: settings.ingame_folder.clone(),
        }
    }
}
