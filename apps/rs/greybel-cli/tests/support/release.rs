use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

use greybel_test_support::port::PortProbe;
use greybel_toolchain::{ReleaseArchive, ReleaseAsset, ReleaseManifest};
use sha2::{Digest, Sha256};

use super::{ProgramFolder, Project};

pub struct ReleaseFeedServer {
    pub url: String,
}

impl ReleaseFeedServer {
    pub fn start(version: &str, program: &str, sha256: Option<&str>) -> Self {
        let (name, archive) = Self::create_archive(program);

        Self::start_with_archive(version, &name, archive, sha256)
    }

    pub fn start_with_programs(version: &str) -> Self {
        let folder = ProgramFolder::path();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));

        for name in ReleaseArchive::PROGRAMS {
            let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);

            zip.start_file(
                format!("greybel-{version}/{file}"),
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored)
                    .large_file(true),
            )
            .expect("an entry");
            zip.write_all(&std::fs::read(folder.join(&file)).expect("reads the program"))
                .expect("its content");
        }

        let archive = zip.finish().expect("the archive").into_inner();

        Self::start_with_archive(version, "greybel.zip", archive, None)
    }

    fn start_with_archive(
        version: &str,
        name: &str,
        archive: Vec<u8>,
        sha256: Option<&str>,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let target = env!("GREYBEL_TARGET");
        let archive_url = format!("{url}/{version}/{name}");
        let sha256 = sha256.map_or_else(
            || {
                Sha256::digest(&archive)
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            },
            str::to_owned,
        );
        let latest = ReleaseManifest {
            version: version.to_owned(),
            tag: format!("greybel/v{version}"),
            assets: BTreeMap::from([(
                target.to_owned(),
                ReleaseAsset {
                    url: archive_url,
                    sha256,
                    size: u32::try_from(archive.len()).expect("a small archive"),
                },
            )]),
            daemons: BTreeMap::new(),
        };
        let files: HashMap<String, Vec<u8>> = HashMap::from([
            ("/latest.json".to_owned(), latest.to_json().into_bytes()),
            (format!("/{version}/{name}"), archive),
        ]);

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
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });

        Self { url }
    }

    fn list_entries(program: &str) -> Vec<(&str, String)> {
        ReleaseArchive::PROGRAMS
            .into_iter()
            .map(|name| {
                let content = if name == "greybel" {
                    program.to_owned()
                } else {
                    format!("the new {name}")
                };

                (name, content)
            })
            .collect()
    }

    fn create_archive(program: &str) -> (String, Vec<u8>) {
        if cfg!(windows) {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));

            for (name, content) in Self::list_entries(program) {
                zip.start_file(
                    format!("greybel-9.9.9/{name}.exe"),
                    zip::write::SimpleFileOptions::default(),
                )
                .expect("an entry");
                zip.write_all(content.as_bytes()).expect("its content");
            }

            (
                "greybel.zip".to_owned(),
                zip.finish().expect("the archive").into_inner(),
            )
        } else {
            let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
                Vec::new(),
                flate2::Compression::fast(),
            ));

            for (name, content) in Self::list_entries(program) {
                let mut header = tar::Header::new_gnu();

                header.set_size(content.len() as u64);
                header.set_mode(0o755);
                header.set_cksum();
                tar.append_data(
                    &mut header,
                    format!("greybel-9.9.9/{name}"),
                    content.as_bytes(),
                )
                .expect("an entry");
            }

            (
                "greybel.tar.gz".to_owned(),
                tar.into_inner()
                    .expect("the archive")
                    .finish()
                    .expect("compressed"),
            )
        }
    }
}

pub fn copy_greybel(project: &Project) -> PathBuf {
    let copy = project.path(if cfg!(windows) {
        "greybel.exe"
    } else {
        "greybel"
    });

    std::fs::copy(ProgramFolder::greybel(), &copy).expect("copies greybel");

    copy
}

pub fn add_companions(project: &Project) {
    for name in ReleaseArchive::PROGRAMS {
        if name != "greybel" {
            std::fs::write(
                project.path(format!("{name}{}", std::env::consts::EXE_SUFFIX)),
                "a companion",
            )
            .expect("writes the companion");
        }
    }
}

pub fn run_doctor(
    project: &Project,
    program: &Path,
    arguments: &[&str],
    feed: &ReleaseFeedServer,
) -> (bool, String) {
    run_doctor_command(
        project,
        Project::create_release_command(program),
        arguments,
        feed,
    )
}

pub fn run_doctor_command(
    project: &Project,
    mut command: Command,
    arguments: &[&str],
    feed: &ReleaseFeedServer,
) -> (bool, String) {
    let game = project.path("game");

    std::fs::create_dir_all(game.join("Grey Hack.app/Contents/Resources/Data/Managed"))
        .expect("the game");
    std::fs::create_dir_all(game.join("BepInEx/config")).expect("the settings folder");
    std::fs::write(
        game.join("BepInEx/config/GreyHackMessageHook.cfg"),
        format!("[General]\n\nPort = {}\n", PortProbe::find()),
    )
    .expect("the settings");

    command
        .args(arguments)
        .arg("--game")
        .arg(&game)
        .env("GREYBEL_TEST_RELEASE_FEED", &feed.url)
        .env("GREYBEL_WORLDS", project.path("worlds"));

    let run = project.run_command(command, &[], "");

    (run.success(), run.stdout() + &run.stderr())
}
