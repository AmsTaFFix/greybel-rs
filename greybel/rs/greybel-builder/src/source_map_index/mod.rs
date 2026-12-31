mod types;

use std::io;
use std::path::Path;

#[cfg(feature = "program")]
use greybel_bundler::BuildOutput;
use greybel_source_map::{LineMap, SourceMap};
use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;
pub use types::SourceMapIndex;

use crate::protocol::BuiltFile;

impl SourceMapIndex {
    pub const FILE_NAME: &str = ".greybel-source-maps.json";

    #[cfg(feature = "program")]
    #[must_use]
    pub fn from_build_output(output: &BuildOutput) -> Self {
        Self {
            ingame_directory: output.upload_directory().trim_end_matches('/').to_owned(),
            build_directory: Some(output.destination.directory.clone()),
            files: output
                .files
                .iter()
                .map(|file| {
                    (
                        file.path.clone(),
                        LineMap::from_source_map(&file.source_map),
                    )
                })
                .collect(),
        }
    }

    #[must_use]
    pub fn output_file(&self) -> BuiltFile {
        BuiltFile {
            path: Self::FILE_NAME.to_owned(),
            code: String::from_utf8(Json::to_bytes(self).expect("a source map index encodes"))
                .expect("JSON is UTF-8"),
        }
    }

    pub fn decode_output_file(file: &BuiltFile) -> Result<Self, typecast_json::Error> {
        let mut reader = JsonReader::new(file.code.as_bytes()).with_validation(true);
        let index = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(index)
    }

    pub fn read_from(folder: &Path) -> io::Result<Option<Self>> {
        let text = match std::fs::read_to_string(folder.join(Self::FILE_NAME)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let file = BuiltFile {
            path: Self::FILE_NAME.to_owned(),
            code: text,
        };

        Self::decode_output_file(&file)
            .map(Some)
            .map_err(io::Error::other)
    }

    #[must_use]
    pub fn is_index_file(path: &str) -> bool {
        path.rsplit(['/', '\\']).next() == Some(Self::FILE_NAME)
    }

    #[must_use]
    pub fn file_path(&self, file: &str) -> Option<&str> {
        let file = file.replace('\\', "/");
        let file = file.as_str();

        if let Some((path, _)) = self.files.get_key_value(file) {
            return Some(path);
        }

        if let Some((path, _)) = file
            .strip_prefix(self.ingame_directory.as_str())
            .and_then(|path| path.strip_prefix('/'))
            .and_then(|path| self.files.get_key_value(path))
        {
            return Some(path);
        }

        let mut matches = self
            .files
            .keys()
            .filter(|path| file.ends_with(&format!("/{path}")));
        let path = matches.next()?;

        matches.next().is_none().then_some(path.as_str())
    }

    #[must_use]
    pub fn find_source_map(&self, file: &str) -> Option<SourceMap> {
        self.files
            .get(self.file_path(file)?)
            .map(LineMap::to_source_map)
    }
}
