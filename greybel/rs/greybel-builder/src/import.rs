use greybel_bundler::OutputFile;
use greybel_deploy::{DeployFile, DeployPlan, SizeViolation};
use greybel_documents::{AsyncResourceProvider, PathResolution, Uri};
use greybel_source_map::SourceMap;

use crate::protocol::{BuildFailure, BuiltFile, Import};
use crate::{DeployObserver, SourceMapIndex};

pub struct ImportRun<'a> {
    message: &'a Import<'a>,
    observer: &'a dyn DeployObserver,
}

impl<'a> ImportRun<'a> {
    pub const fn new(message: &'a Import<'a>, observer: &'a dyn DeployObserver) -> Self {
        Self { message, observer }
    }

    pub async fn run<P: AsyncResourceProvider>(
        &self,
        files: impl FnOnce(PathResolution) -> P,
    ) -> Result<u32, BuildFailure> {
        let message = self.message;
        let root = message.root_uri()?;
        let provider = files(PathResolution::new(Vec::<String>::new()));
        let builds = BuildFolder::read_all(message, &provider).await?;
        let directory = message.ingame_directory.trim().trim_end_matches('/');
        let mut files = Vec::new();

        for source in &message.file_uris()? {
            let code = provider.read(source).await.ok().flatten().ok_or_else(|| {
                BuildFailure::create_invalid(format!("{} can't be read", source.label()))
            })?;
            let path = match BuildFolder::find_ingame_path(&builds, source) {
                Some(path) => path,
                None => {
                    let path = PathResolution::strip_folder(&root, source)
                        .filter(|path| !path.is_empty())
                        .ok_or_else(|| {
                            BuildFailure::create_invalid(format!(
                                "{} isn't in {}",
                                source.label(),
                                root.label()
                            ))
                        })?;

                    format!("{directory}/{path}")
                }
            };

            files.push(OutputFile {
                source: source.clone(),
                path,
                code,
                source_map: SourceMap::default(),
            });
        }

        if let Some(violation) = files.iter().find_map(OutputFile::size_violation) {
            return Err(SizeViolation(violation).into());
        }

        let count = u32::try_from(files.len()).unwrap_or(u32::MAX);
        let plan = DeployPlan {
            files: files
                .into_iter()
                .map(|file| DeployFile {
                    path: file.path,
                    content: file.code,
                    is_temporary: false,
                })
                .collect(),
            ..DeployPlan::default()
        }
        .with_title(Some(&root), None);

        self.observer.deploy(message.port, plan).await?;

        Ok(count)
    }
}

struct BuildFolder {
    folder: Uri,
    index: SourceMapIndex,
}

impl BuildFolder {
    async fn read_all(
        message: &Import<'_>,
        provider: &impl AsyncResourceProvider,
    ) -> Result<Vec<Self>, BuildFailure> {
        let mut builds = Vec::new();

        for file in message
            .files
            .iter()
            .filter(|file| SourceMapIndex::is_index_file(file))
        {
            let uri = Uri::parse(file).map_err(BuildFailure::from_uri_error)?;
            let code = provider.read(&uri).await.ok().flatten().ok_or_else(|| {
                BuildFailure::create_invalid(format!("{} can't be read", uri.label()))
            })?;
            let index = SourceMapIndex::decode_output_file(&BuiltFile {
                path: SourceMapIndex::FILE_NAME.to_owned(),
                code,
            })
            .map_err(|error| {
                BuildFailure::create_invalid(format!("{} can't be read: {error}", uri.label()))
            })?;

            builds.push(Self {
                folder: uri.dirname().map_err(BuildFailure::from_uri_error)?,
                index,
            });
        }

        Ok(builds)
    }

    fn find_ingame_path(builds: &[Self], source: &Uri) -> Option<String> {
        builds
            .iter()
            .filter_map(|build| Some((build.folder.path().len(), build.place(source)?)))
            .max_by_key(|(length, _)| *length)
            .map(|(_, path)| path)
    }

    fn place(&self, source: &Uri) -> Option<String> {
        let path =
            PathResolution::strip_folder(&self.folder, source).filter(|path| !path.is_empty())?;
        let index = &self.index;
        let directory = if index.files.contains_key(path) {
            &index.ingame_directory
        } else {
            index
                .build_directory
                .as_ref()
                .unwrap_or(&index.ingame_directory)
        };

        Some(format!("{}/{path}", directory.trim_end_matches('/')))
    }
}

impl Import<'_> {
    pub(crate) fn root_uri(&self) -> Result<Uri, BuildFailure> {
        Uri::parse(&self.root).map_err(BuildFailure::from_uri_error)
    }

    pub(crate) fn file_uris(&self) -> Result<Vec<Uri>, BuildFailure> {
        self.files
            .iter()
            .filter(|file| !SourceMapIndex::is_index_file(file))
            .map(|file| Uri::parse(file).map_err(BuildFailure::from_uri_error))
            .collect()
    }
}
