use std::path::{Path, PathBuf};

use typedef_schema::{Schema, TypeKind, VersionHistory};

struct SchemaSource {
    folder: PathBuf,
}

impl SchemaSource {
    const TAG: &str = "drawing";

    fn generate(&self) -> String {
        let history = VersionHistory::<Schema>::load(&self.folder)
            .unwrap_or_else(|error| panic!("{}: {error}", self.folder.display()));
        let version = history
            .latest()
            .expect("a version of the terminal extension");
        let Some(TypeKind::Union(variants)) = version
            .definition
            .find_declaration("Command")
            .map(|declaration| &declaration.kind)
        else {
            panic!("the terminal extension has a union Command");
        };
        let patterns: Vec<String> = variants
            .iter()
            .filter(|variant| variant.tags.has(Self::TAG))
            .map(|variant| format!("Self::{} {{ .. }}", variant.name))
            .collect();

        format!(
            "impl Command {{\n    #[must_use]\n    pub const fn affects_scene(&self) -> bool {{\n        matches!(self, {})\n    }}\n}}\n",
            patterns.join(" | ")
        )
    }
}

fn main() {
    let source = SchemaSource {
        folder: Path::new(env!("SCHEMAS")).join("terminal-extension"),
    };
    let output = Path::new(&std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("drawing.rs");

    std::fs::write(&output, source.generate()).expect("the drawing commands are written");
    println!("cargo::rerun-if-changed={}", source.folder.display());
}
