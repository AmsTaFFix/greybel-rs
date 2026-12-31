pub struct DeployScript;

impl DeployScript {
    /// Transpiled from `script/main.src` by greybel-deploy's tests.
    pub const CODE: &str = include_str!("../script/script.src");
    const RECORD: &str = "--record=";
    const TEMPORARY_FOLDER: &str = "--temporary-folder=";

    #[must_use]
    pub fn create_arguments(
        temporary_folder: Option<&str>,
        record_name: Option<&str>,
    ) -> Vec<String> {
        [
            (Self::TEMPORARY_FOLDER, temporary_folder),
            (Self::RECORD, record_name),
        ]
        .into_iter()
        .filter_map(|(name, value)| {
            value
                .filter(|value| !value.is_empty())
                .map(|value| format!("{name}{value}"))
        })
        .collect()
    }
}
