mod join;
mod request;
mod resolution;

use std::future::Future;
use std::io;

pub use request::{ResourceRequest, ResourceResponse};
pub use resolution::PathResolution;
use vscode_uri::Uri;

pub trait ResourceProvider {
    fn resolve(&self, target: &str) -> Uri;
    fn resolve_relative(&self, source: &Uri, target: &str) -> Uri;
    fn read(&self, uri: &Uri) -> io::Result<Option<String>>;
}

pub trait AsyncResourceProvider {
    fn resolve(&self, target: &str) -> impl Future<Output = io::Result<Uri>>;
    fn resolve_relative(&self, source: &Uri, target: &str)
    -> impl Future<Output = io::Result<Uri>>;

    fn read(&self, uri: &Uri) -> impl Future<Output = io::Result<Option<String>>>;

    fn find_files(
        &self,
        folder: &Uri,
        include: &str,
        exclude: Option<&str>,
    ) -> impl Future<Output = io::Result<Vec<Uri>>> {
        let _ = (folder, include, exclude);

        async { Ok(Vec::new()) }
    }

    fn read_bytes(&self, uri: &Uri) -> impl Future<Output = io::Result<Option<Vec<u8>>>> {
        let _ = uri;

        async {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "this provider reads text files only",
            ))
        }
    }
}
