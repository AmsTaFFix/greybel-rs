use std::path::{Path, PathBuf};

use super::MessageHook;
use crate::assembly::Assembly;
use crate::bepinex::BepInExMajor;
use crate::error::{SetupError, SetupResult};
use crate::game::{GameLayout, GameProcess, SystemGameProcess};

pub struct HookInstaller<'a> {
    game: &'a GameLayout,
    process: &'a dyn GameProcess,
}

impl<'a> HookInstaller<'a> {
    const EXTENSIONS: [&'static str; 2] = ["dll", "pdb"];

    #[must_use]
    pub fn new(game: &'a GameLayout) -> Self {
        Self::with_process(game, &SystemGameProcess)
    }

    #[must_use]
    pub fn with_process(game: &'a GameLayout, process: &'a dyn GameProcess) -> Self {
        Self { game, process }
    }

    pub fn install(&self, major: BepInExMajor, assembly: &Path) -> SetupResult<PathBuf> {
        let name = MessageHook::resolve_assembly_name(major);

        if assembly.file_stem().is_none_or(|stem| stem != name) {
            return Err(SetupError::HookFileWrong {
                path: assembly.to_path_buf(),
                major: major.number(),
                assembly_name: name,
            });
        }

        self.check_process()?;
        self.remove_files()?;

        let plugins = self.game.plugins_folder();
        let target = plugins.join(format!("{name}.dll"));

        std::fs::create_dir_all(&plugins).map_err(SetupError::map_io(&plugins))?;
        std::fs::copy(assembly, &target).map_err(SetupError::map_io(assembly))?;

        let symbols = assembly.with_extension("pdb");

        if symbols.is_file() {
            std::fs::copy(&symbols, plugins.join(format!("{name}.pdb")))
                .map_err(SetupError::map_io(&symbols))?;
        }

        Ok(target)
    }

    pub fn remove(&self) -> SetupResult<()> {
        self.check_process()?;

        self.remove_files()
    }

    fn check_process(&self) -> SetupResult<()> {
        if self.process.is_active(self.game) {
            return Err(SetupError::GameActive);
        }

        Ok(())
    }

    fn remove_files(&self) -> SetupResult<()> {
        let plugins = self.game.plugins_folder();

        for major in BepInExMajor::ALL {
            for extension in Self::EXTENSIONS {
                let path = plugins.join(format!(
                    "{}.{extension}",
                    MessageHook::resolve_assembly_name(major)
                ));

                match std::fs::remove_file(&path) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(SetupError::map_io(&path)(error));
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }

    #[must_use]
    pub fn assemblies(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .assembly_files()
            .iter()
            .filter_map(|path| path.file_stem())
            .map(|stem| stem.to_string_lossy().into_owned())
            .collect();

        names.sort();

        names
    }

    fn assembly_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let mut folders = vec![self.game.plugins_folder()];

        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };

            for path in entries.flatten().map(|entry| entry.path()) {
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|extension| extension == "dll") {
                    files.push(path);
                }
            }
        }

        files
    }

    #[must_use]
    pub fn current_build(&self) -> Option<String> {
        let builds = BepInExMajor::ALL.map(MessageHook::resolve_assembly_name);

        self.assemblies()
            .into_iter()
            .find(|name| builds.contains(&name.as_str()))
    }

    #[must_use]
    pub fn build_version(&self, name: &str) -> Option<String> {
        let path = self
            .assembly_files()
            .into_iter()
            .find(|path| path.file_stem().is_some_and(|stem| *stem == *name))?;
        let version = Assembly::new(&path).product_version();

        (!version.is_empty()).then_some(version)
    }
}
