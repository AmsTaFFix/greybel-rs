pub struct PageFile {
    pub name: &'static str,
    pub content_type: &'static str,
    pub gzip: &'static [u8],
}

impl PageFile {
    /// Empty when greyhack-script-window-page was not built.
    pub const ALL: &'static [Self] = include!(concat!(env!("OUT_DIR"), "/window_page.rs"));

    pub fn find(name: &str) -> Option<&'static Self> {
        Self::ALL.iter().find(|file| file.name == name)
    }

    pub const fn is_embedded() -> bool {
        !Self::ALL.is_empty()
    }
}
