use std::fs::{self, File};
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;

struct WindowPage {
    folder: PathBuf,
    output: PathBuf,
}

impl WindowPage {
    const FILES: [(&'static str, &'static str); 3] = [
        ("index.html", "text/html; charset=utf-8"),
        ("page.js", "text/javascript; charset=utf-8"),
        ("window.wasm", "application/wasm"),
    ];
    const FOLDER_VARIABLE: &'static str = "GREYBEL_WINDOW_PAGE";
    const RELEASE_VARIABLE: &'static str = "GREYBEL_RELEASE_BUILD";

    fn locate(manifest: &Path, output: PathBuf) -> Self {
        let folder = std::env::var_os(Self::FOLDER_VARIABLE).map_or_else(
            || manifest.join("../../../greybel/ts/greyhack-script-window-page/dist"),
            PathBuf::from,
        );

        Self { folder, output }
    }

    fn has_files(&self) -> bool {
        Self::FILES
            .iter()
            .all(|(name, _)| self.folder.join(name).is_file())
    }

    fn is_release() -> bool {
        std::env::var_os(Self::RELEASE_VARIABLE).is_some_and(|value| !value.is_empty())
    }

    fn write(&self) {
        println!("cargo::rerun-if-env-changed={}", Self::FOLDER_VARIABLE);
        println!("cargo::rerun-if-env-changed={}", Self::RELEASE_VARIABLE);
        for (name, _) in Self::FILES {
            println!(
                "cargo::rerun-if-changed={}",
                self.folder.join(name).display()
            );
        }

        let has_files = self.has_files();

        assert!(
            has_files || !Self::is_release(),
            "a release embeds the script window page: build greybel/ts/greyhack-script-window-page first, or set {} \
             to its dist folder",
            Self::FOLDER_VARIABLE
        );

        let mut entries = String::new();

        if has_files {
            for (name, content_type) in Self::FILES {
                let archive = self.output.join(format!("{name}.gz"));

                self.compress(&self.folder.join(name), &archive);
                entries.push_str(&format!(
                    "    PageFile {{ name: {name:?}, content_type: {content_type:?}, gzip: include_bytes!({:?}) }},\n",
                    archive.display().to_string()
                ));
            }
        }

        fs::write(
            self.output.join("window_page.rs"),
            format!("&[\n{entries}]\n"),
        )
        .expect("OUT_DIR is writable");
    }

    fn compress(&self, source: &Path, target: &Path) {
        let content = fs::read(source).expect("the page's files are readable");
        let mut encoder = GzEncoder::new(
            BufWriter::new(File::create(target).expect("OUT_DIR is writable")),
            Compression::best(),
        );

        encoder.write_all(&content).expect("OUT_DIR is writable");
        encoder
            .finish()
            .and_then(|mut writer| writer.flush())
            .expect("OUT_DIR is writable");
    }
}

fn main() {
    let target = std::env::var("TARGET").expect("Cargo sets TARGET");

    println!("cargo::rustc-env=GREYBEL_TARGET={target}");

    let manifest =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"));
    let output = PathBuf::from(std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR"));

    WindowPage::locate(&manifest, output).write();
}
