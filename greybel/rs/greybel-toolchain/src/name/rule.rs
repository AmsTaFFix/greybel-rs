/// A release build uses greybel-cli's version; other builds use `dev/<branch>`.
pub struct ToolchainName;

impl ToolchainName {
    pub const DEVELOPMENT_PREFIX: &'static str = "dev/";
    const UNKNOWN_CHECKOUT: &'static str = "unknown";

    /// `branch` is the output of `git rev-parse --abbrev-ref HEAD`, which is `HEAD` on a detached HEAD; `commit` then
    /// names the checkout.
    #[must_use]
    pub fn from_build(
        release_version: Option<&str>,
        branch: Option<&str>,
        commit: Option<&str>,
    ) -> String {
        if let Some(version) = release_version {
            return version.to_owned();
        }

        let checkout = match branch {
            Some("HEAD") => commit,
            branch => branch,
        }
        .map(Self::sanitize)
        .filter(|checkout| Self::is_development(&format!("{}{checkout}", Self::DEVELOPMENT_PREFIX)))
        .unwrap_or_else(|| Self::UNKNOWN_CHECKOUT.to_owned());

        format!("{}{checkout}", Self::DEVELOPMENT_PREFIX)
    }

    #[must_use]
    pub fn is_development(name: &str) -> bool {
        name.strip_prefix(Self::DEVELOPMENT_PREFIX)
            .is_some_and(|checkout| {
                !checkout.is_empty()
                    && checkout != "."
                    && checkout != ".."
                    && checkout.chars().all(Self::is_allowed)
            })
    }

    fn sanitize(branch: &str) -> String {
        branch
            .chars()
            .map(|character| {
                if Self::is_allowed(character) {
                    character
                } else {
                    '-'
                }
            })
            .collect()
    }

    fn is_allowed(character: char) -> bool {
        character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
    }
}
