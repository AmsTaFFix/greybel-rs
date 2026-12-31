use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use greybel_toolchain::{ReleaseArchive, ReleaseAsset, ReleaseFeed, ReleaseManifest};
use sha2::{Digest, Sha256};

pub struct FeedServer {
    pub url: String,
    archive_requests: Arc<AtomicUsize>,
}

impl FeedServer {
    pub fn start(version: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let archive = Self::build_archive(version);
        let archive_path = format!("/{version}/greybel.tar.gz");
        let manifest = ReleaseManifest {
            version: version.to_owned(),
            tag: format!("greybel/v{version}"),
            assets: BTreeMap::from([(
                ReleaseFeed::TARGET.to_owned(),
                ReleaseAsset {
                    url: format!("{url}{archive_path}"),
                    sha256: Sha256::digest(&archive).iter().fold(
                        String::new(),
                        |mut text, byte| {
                            let _ = write!(text, "{byte:02x}");

                            text
                        },
                    ),
                    size: u32::try_from(archive.len()).expect("a small archive"),
                },
            )]),
            daemons: BTreeMap::new(),
        };
        let files: HashMap<String, Vec<u8>> = HashMap::from([
            (
                format!("/{version}/release.json"),
                manifest.to_json().into_bytes(),
            ),
            (archive_path.clone(), archive),
        ]);
        let archive_requests = Arc::new(AtomicUsize::new(0));
        let requests = Arc::clone(&archive_requests);

        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let mut request = String::new();
                let _ = BufReader::new(&stream).read_line(&mut request);
                let path = request.split_whitespace().nth(1).unwrap_or_default();

                if path == archive_path {
                    requests.fetch_add(1, Ordering::Relaxed);
                }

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

        Self {
            url,
            archive_requests,
        }
    }

    pub fn count_archive_requests(&self) -> usize {
        self.archive_requests.load(Ordering::Relaxed)
    }

    fn build_archive(version: &str) -> Vec<u8> {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));

        for name in ReleaseArchive::PROGRAMS {
            let content = format!("{name} {version}");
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
}
