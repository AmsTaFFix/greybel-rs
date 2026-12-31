use greybel_bundler::AssetBundle;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeployReport {
    pub write_count: u32,
    pub match_count: u32,
    pub deletions: Vec<String>,
    pub programs: Vec<String>,
}

impl DeployReport {
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "{} written, {} unchanged, {} deleted, {} compiled",
            self.write_count,
            self.match_count,
            self.deletions.len(),
            self.programs.len()
        )
    }

    #[must_use]
    pub fn describe_assets(&self) -> String {
        format!(
            "Assets: {} written, {} unchanged, {} deleted.",
            self.write_count,
            self.match_count,
            self.deletions.len()
        )
    }

    #[must_use]
    pub fn summarize_assets(&self, assets: &AssetBundle) -> String {
        match assets.files.first() {
            Some(first) => format!(
                "{} They are in {}/: {} is {}.",
                self.describe_assets(),
                assets.ingame_folder,
                first.path,
                assets.ingame_path(first)
            ),
            None => self.describe_assets(),
        }
    }
}
