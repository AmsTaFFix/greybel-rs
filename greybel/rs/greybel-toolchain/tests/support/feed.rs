use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use greybel_toolchain::{
    ReleaseArchive, ReleaseAsset, ReleaseFeed, ReleaseManifest, ToolchainStore,
};
use sha2::{Digest, Sha256};

pub struct FeedServer {
    pub url: String,
}

pub struct FeedRelease<'a> {
    pub version: &'a str,
    pub program: &'a str,
    pub has_manifest: bool,
    pub sha256: Option<&'a str>,
}

impl FeedRelease<'static> {
    pub const NEW: Self = Self {
        version: "0.4.1",
        program: "greybel 0.4.1",
        has_manifest: true,
        sha256: None,
    };
    pub const OLD: Self = Self {
        version: "0.3.0",
        program: "greybel 0.3.0",
        has_manifest: true,
        sha256: None,
    };
}

impl FeedServer {
    /// The last of `releases` is the newest.
    pub fn start(releases: &[FeedRelease<'_>]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let mut files: HashMap<String, Vec<u8>> = HashMap::new();

        for release in releases {
            let archive = Self::build_archive(release.program);
            let name = format!("greybel-{}-{}.tar.gz", release.version, ReleaseFeed::TARGET);
            let sha256 = release
                .sha256
                .map_or_else(|| Self::compute_sha256(&archive), str::to_owned);
            let manifest = ReleaseManifest {
                version: release.version.to_owned(),
                tag: format!("greybel/v{}", release.version),
                assets: BTreeMap::from([(
                    ReleaseFeed::TARGET.to_owned(),
                    ReleaseAsset {
                        url: format!("{url}/{}/{name}", release.version),
                        sha256,
                        size: u32::try_from(archive.len()).expect("a small archive"),
                    },
                )]),
                daemons: BTreeMap::new(),
            }
            .to_json()
            .into_bytes();

            if release.has_manifest {
                files.insert(
                    format!("/{}/release.json", release.version),
                    manifest.clone(),
                );
            }

            files.insert("/latest.json".to_owned(), manifest);
            files.insert(format!("/{}/{name}", release.version), archive);
        }

        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let mut request = String::new();
                let _ = BufReader::new(&stream).read_line(&mut request);
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = files.get(path).map_or(("404 Not Found", &[][..]), |body| {
                    ("200 OK", body.as_slice())
                });
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });

        Self { url }
    }

    pub fn create_store(&self, name: &str) -> ToolchainStore {
        let folder =
            std::env::temp_dir().join(format!("greybel-toolchain-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);

        ToolchainStore::new(
            folder,
            ReleaseFeed::from_url(&self.url),
            "greybel-toolchain-test",
        )
    }

    pub fn resolve_program_path(store: &ToolchainStore, version: &str) -> PathBuf {
        store.folder().join(version).join(ReleaseArchive::PROGRAM)
    }

    fn build_archive(program: &str) -> Vec<u8> {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));

        for name in ReleaseArchive::PROGRAMS {
            let content = if name == "greybel" { program } else { name };
            let mut header = tar::Header::new_gnu();

            header.set_size(content.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(
                    &mut header,
                    format!("greybel/{name}{}", std::env::consts::EXE_SUFFIX),
                    content.as_bytes(),
                )
                .expect("adds the program");
        }

        builder
            .into_inner()
            .and_then(flate2::write::GzEncoder::finish)
            .expect("writes the archive")
    }

    fn compute_sha256(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .fold(String::new(), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");

                text
            })
    }
}
