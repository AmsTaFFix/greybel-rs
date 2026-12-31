use greyhack_behaviour::{FileData, FileKind};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ContentFile {
    pub user: String,
    pub name: String,
    pub data: FileData,
}

impl ContentFile {
    pub(super) fn new(user: &str, name: String, kind: FileKind, content: String) -> Self {
        Self {
            user: user.to_owned(),
            data: FileData {
                kind,
                content,
                size: FileData::calculate_binary_size(&name, false),
                ..FileData::default()
            },
            name,
        }
    }
}
