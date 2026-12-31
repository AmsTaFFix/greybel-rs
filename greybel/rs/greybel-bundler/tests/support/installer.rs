use greybel_bundler::{BuildOutput, Installer, InstallerScript};

pub fn generate_scripts(output: &BuildOutput) -> Vec<InstallerScript> {
    Installer::new(output, Installer::DEFAULT_MAX_CHARS)
        .scripts()
        .expect("fits")
}

pub fn char_count(text: &str) -> usize {
    text.encode_utf16().count()
}
