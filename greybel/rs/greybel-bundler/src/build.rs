use greybel_core::Dialect;
use greybel_documents::{
    AsyncResourceProvider, ModuleGraph, ModuleId, ResourceProvider, Uri, Workspace,
};
use greybel_transpiler::{PathMapping, TranspileOptions, Transpiler};
use vscode_uri::UriChange;

use crate::destination::Destination;
use crate::error::{BuildError, Result};
use crate::options::BuildOptions;
use crate::output::{BuildOutput, OutputFile};

#[derive(Debug, Clone)]
pub struct Build {
    options: BuildOptions,
    destination: Destination,
}

impl Build {
    const GENERAL: &str = "general";
    const PARAMS: &str = "params";

    #[must_use]
    pub fn new(options: BuildOptions, rng: &mut fastrand::Rng, entries: &[Uri]) -> Self {
        let destination = Destination::new(&options.ingame_directory, rng, entries);

        Self {
            options,
            destination,
        }
    }

    #[must_use]
    pub fn destination(&self) -> &Destination {
        &self.destination
    }

    pub fn run(&self, entries: &[Uri], provider: &impl ResourceProvider) -> Result<BuildOutput> {
        self.check(entries)?;

        let mut workspace = Workspace::new(self.options.transpile.load_options());

        for entry in entries {
            workspace.load(entry, provider)?;
        }

        self.finish(&workspace, entries)
    }

    pub async fn run_async(
        &self,
        entries: &[Uri],
        provider: &impl AsyncResourceProvider,
    ) -> Result<BuildOutput> {
        self.check(entries)?;

        let mut workspace = Workspace::new(self.options.transpile.load_options());

        for entry in entries {
            workspace.load_async(entry, provider).await?;
        }

        self.finish(&workspace, entries)
    }

    fn check(&self, entries: &[Uri]) -> Result<()> {
        if entries.is_empty() {
            return Err(BuildError::NoEntries);
        }

        if self.options.output_name.is_some() && entries.len() != 1 {
            return Err(BuildError::OutputNameWithEntries(entries.len()));
        }

        Ok(())
    }

    fn finish(&self, workspace: &Workspace, entries: &[Uri]) -> Result<BuildOutput> {
        let graphs = entries
            .iter()
            .map(|entry| workspace.module_graph(entry))
            .collect::<Result<Vec<_>, _>>()?;
        let mut modules = graphs.iter().flat_map(Self::output_modules);
        let mut folder = CommonFolder::new(modules.next().ok_or(BuildError::NoEntries)?);

        for module in modules {
            folder.include(module)?;
        }

        let root = folder.into_uri()?;
        let mapping = PathMapping {
            local_root: root.clone(),
            ingame_directory: if self.options.auto_compile.is_some() {
                self.destination.resources.clone()
            } else {
                self.destination.directory.clone()
            },
        };
        let options = self.transpile_options(mapping.clone());
        let transpiler = Transpiler::new(&options);
        let mut files: Vec<OutputFile> = Vec::new();
        let mut entry_paths = Vec::new();

        for graph in &graphs {
            let outputs = transpiler.transpile_graph(graph)?;

            for (index, output) in outputs.into_iter().enumerate() {
                let mut path = mapping.relative_path(&output.target).ok_or_else(|| {
                    BuildError::NoCommonFolder(root.clone(), output.target.clone())
                })?;

                if index == 0 {
                    if let Some(name) = &self.options.output_name {
                        path = Self::replace_file_name(&path, name);
                    }

                    entry_paths.push(path.clone());
                }

                let file = OutputFile {
                    source: output.target,
                    path,
                    code: output.code,
                    source_map: output.source_map,
                };

                match files.iter_mut().find(|entry| entry.path == file.path) {
                    Some(entry) => *entry = file,
                    None => files.push(file),
                }
            }
        }

        let mut output = BuildOutput {
            root,
            files,
            entries: entry_paths,
            destination: self.destination.clone(),
            auto_compile: self.options.auto_compile,
            split_parts: 0,
        };

        if let Some(split) = self.options.split {
            crate::split::OutputSplitter::new(split, output.upload_directory()).run(&mut output)?;
        }

        Ok(output)
    }

    fn output_modules(graph: &ModuleGraph) -> impl Iterator<Item = &Uri> {
        let main = graph.entry();
        let natives = main.map_or(&[][..], |main| graph.native_imports(main));

        main.into_iter()
            .chain(natives.iter().copied())
            .map(|id: ModuleId| &graph.module(id).uri)
    }

    fn transpile_options(&self, mapping: PathMapping) -> TranspileOptions {
        TranspileOptions {
            path_mapping: Some(mapping),
            excluded_names: Self::excluded_names(&self.options.transpile),
            native_functions: Self::native_functions(&self.options.transpile),
            ..self.options.transpile.clone()
        }
    }

    pub(crate) fn excluded_names(options: &TranspileOptions) -> Vec<String> {
        let mut excluded_names = options.excluded_names.clone();

        excluded_names.push(Self::PARAMS.to_owned());

        excluded_names
    }

    pub(crate) fn native_functions(options: &TranspileOptions) -> Vec<String> {
        let api = match options.dialect {
            Dialect::MiniScript => miniscript_meta::container(),
            Dialect::Greybel | Dialect::GreyScript => greyscript_meta::container(),
        };

        api.signature(Self::GENERAL)
            .into_iter()
            .flat_map(|signature| signature.definitions().keys().cloned())
            .collect()
    }

    fn replace_file_name(path: &str, name: &str) -> String {
        match path.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{name}"),
            None => name.to_owned(),
        }
    }
}

struct CommonFolder<'a> {
    first: &'a Uri,
    segments: Vec<String>,
}

impl<'a> CommonFolder<'a> {
    fn new(first: &'a Uri) -> Self {
        Self {
            first,
            segments: Self::split_folder(first),
        }
    }

    fn include(&mut self, uri: &'a Uri) -> Result<()> {
        if uri.scheme() != self.first.scheme() || uri.authority() != self.first.authority() {
            return Err(BuildError::NoCommonFolder(self.first.clone(), uri.clone()));
        }

        let other = Self::split_folder(uri);
        let common = self
            .segments
            .iter()
            .zip(&other)
            .take_while(|(left, right)| left == right)
            .count();

        // Without a shared drive the output paths would start with a drive letter, and joining such a path onto the
        // output folder replaces the folder on Windows.
        if common == 0 && (Self::has_drive(&self.segments) || Self::has_drive(&other)) {
            return Err(BuildError::NoCommonFolder(self.first.clone(), uri.clone()));
        }

        self.segments.truncate(common);

        Ok(())
    }

    fn into_uri(self) -> Result<Uri> {
        let path = format!("/{}", self.segments.join("/"));

        self.first
            .with(UriChange {
                path: Some(path),
                query: Some(String::new()),
                fragment: Some(String::new()),
                ..UriChange::default()
            })
            .map_err(|_| BuildError::NoCommonFolder(self.first.clone(), self.first.clone()))
    }

    fn has_drive(segments: &[String]) -> bool {
        segments.first().is_some_and(
            |segment| matches!(segment.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic()),
        )
    }

    fn split_folder(uri: &Uri) -> Vec<String> {
        let path = uri.comparable_path();
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);

        folder
            .split('/')
            .filter(|segment| !segment.is_empty())
            .map(str::to_owned)
            .collect()
    }
}
