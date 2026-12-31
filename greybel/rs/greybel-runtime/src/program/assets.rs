use greybel_bundler::{
    AssetBundle, AssetSelection, BundleLayout, BundleModule, PackBundle, PackEntry, PackModule,
    PackOverlay, PackSelection,
};
use greybel_documents::{AsyncResourceProvider, Uri};

use crate::protocol::{Launch, LaunchFailure, LogMessage, PackModuleDifference};
use crate::uri::EditorUri as _;

#[derive(Default)]
pub(crate) struct AssetCollection {
    pub bundle: Option<AssetBundle>,
    pub pack: PackBundle,
    pub bundle_module: Option<BundleModule>,
}

impl AssetCollection {
    pub(crate) fn create_difference_messages(&self) -> Vec<LogMessage<'static>> {
        let pack = self
            .pack
            .modules
            .iter()
            .filter(|module| !module.is_current)
            .map(|module| LogMessage {
                text: PackModule::describe_difference(&module.path).into(),
                location: None,
                pack_module: Some(PackModuleDifference {
                    path: module.path.clone(),
                    content_hash: module.hash_content(),
                }),
            });
        let bundle = self
            .bundle_module
            .iter()
            .filter(|module| !module.is_current)
            .map(|module| LogMessage {
                text: format!(
                    "The build.assets.bundle module {} doesn't match the assets; the run used the module they \
                     generate now, which a build writes to the project.",
                    module.path
                )
                .into(),
                location: None,
                pack_module: None,
            });

        pack.chain(bundle).collect()
    }

    pub(crate) fn overlay<P: AsyncResourceProvider>(&self, provider: P) -> PackOverlay<P> {
        let mut overlay = PackOverlay::new(provider, &self.pack);

        self.add_modules(&mut overlay);

        overlay
    }

    pub(crate) fn add_modules<P: AsyncResourceProvider>(&self, overlay: &mut PackOverlay<P>) {
        overlay.extend(&self.pack);

        if let Some(module) = &self.bundle_module {
            overlay.insert(module.source.clone(), module.content.clone());
        }
    }
}

impl Launch<'_> {
    pub(crate) async fn collect_assets(
        &self,
        provider: &impl AsyncResourceProvider,
    ) -> Result<AssetCollection, LaunchFailure> {
        if self.assets.is_none() && self.pack.is_none() {
            return Ok(AssetCollection::default());
        }

        let root = match &self.root {
            Some(root) => Uri::parse(&root.to_canonical()),
            None => Uri::parse(&self.entry.to_canonical()).and_then(|entry| entry.dirname()),
        }
        .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let invalid = |error: String| LaunchFailure::create_invalid(error);
        let mut bundle_module = None;
        let mut bundle = match &self.assets {
            Some(settings) => {
                let selection = AssetSelection {
                    files: settings.files.clone(),
                    exclude: settings.exclude.clone(),
                    ingame_folder: settings.ingame_folder.clone(),
                }
                .collect(&root, provider)
                .await
                .map_err(|error| invalid(error.to_string()))?;

                match &settings.bundle_module {
                    Some(module) => {
                        let (bundle, module) = BundleLayout {
                            module: module.clone(),
                        }
                        .apply(&selection, &root, provider)
                        .await
                        .map_err(|error| invalid(error.to_string()))?;

                        bundle_module = Some(module);

                        bundle
                    }
                    None => selection,
                }
            }
            None => AssetBundle {
                ingame_folder: String::new(),
                project_key: AssetBundle::create_project_key(&root),
                files: Vec::new(),
            },
        };
        let mut pack = PackBundle::default();

        if let Some(settings) = &self.pack {
            let asset_paths: Vec<String> =
                bundle.files.iter().map(|file| file.path.clone()).collect();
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

            pack = selection
                .collect(&root, provider, &asset_paths)
                .await
                .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
            settings
                .ingame_folder
                .trim_end_matches('/')
                .clone_into(&mut bundle.ingame_folder);
            bundle.files.extend(std::mem::take(&mut pack.parts));
        }

        Ok(AssetCollection {
            bundle: Some(bundle),
            pack,
            bundle_module,
        })
    }
}
