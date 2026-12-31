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
    requests: Arc<AtomicUsize>,
}

impl FeedServer {
    pub fn start(version: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let archive = Self::build_archive(version);
        let name = format!("greybel-{version}-{}.tar.gz", ReleaseFeed::TARGET);
        let manifest = ReleaseManifest {
            version: version.to_owned(),
            tag: format!("greybel/v{version}"),
            assets: BTreeMap::from([(
                ReleaseFeed::TARGET.to_owned(),
                ReleaseAsset {
                    url: format!("{url}/{version}/{name}"),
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
        }
        .to_json()
        .into_bytes();
        let files: HashMap<String, Vec<u8>> = HashMap::from([
            ("/latest.json".to_owned(), manifest.clone()),
            (format!("/{version}/release.json"), manifest),
            (format!("/{version}/{name}"), archive),
        ]);

        let requests = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&requests);

        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    continue;
                };

                counter.fetch_add(1, Ordering::SeqCst);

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

        Self { url, requests }
    }

    pub fn count_requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }

    pub fn feed(&self) -> ReleaseFeed {
        ReleaseFeed::from_url(&self.url)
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
