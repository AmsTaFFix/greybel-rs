use crate::project::Project;

impl Project {
    pub const ASSET_FOLDER_VARIABLE: &'static str = "ASSET_FOLDER";

    #[must_use]
    pub fn asset_ingame_folder(&self) -> Option<String> {
        let build = &self.manifest.build;

        if build.assets.files.is_empty() && build.pack.is_empty() {
            return None;
        }

        let folder = build.assets.ingame_folder.trim_end_matches('/');

        Some(if folder.starts_with('/') {
            folder.to_owned()
        } else {
            format!("{}/{folder}", build.ingame_directory.trim_end_matches('/'))
        })
    }

    pub(crate) fn insert_asset_variable(&mut self) {
        let Some(folder) = self.asset_ingame_folder() else {
            return;
        };

        for variables in [&mut self.build_variables, &mut self.run_variables] {
            variables
                .entry(Self::ASSET_FOLDER_VARIABLE.to_owned())
                .or_insert_with(|| format!("{folder}/"));
        }
    }
}
