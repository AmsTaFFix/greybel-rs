mod rule;

pub use rule::ToolchainName;

impl ToolchainName {
    /// Set by the build script; `GREYBEL_RELEASE_BUILD` selects greybel-cli's version.
    pub const BUILD: &'static str = env!("GREYBEL_TOOLCHAIN_NAME");
    /// Installs this checkout's programs as `dev/<branch>`.
    pub const BUILD_COMMAND: &'static str = "make install-toolchain";
    /// Integration tests use this to select a release; release builds ignore it.
    pub const TEST_VARIABLE: &'static str = "GREYBEL_TEST_TOOLCHAIN_NAME";

    #[must_use]
    pub fn current() -> &'static str {
        #[cfg(debug_assertions)]
        {
            static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

            if let Some(name) = NAME
                .get_or_init(|| {
                    std::env::var(Self::TEST_VARIABLE)
                        .ok()
                        .filter(|name| !name.is_empty())
                })
                .as_deref()
            {
                return name;
            }
        }

        Self::BUILD
    }
}
