use greybel_documents_fs_provider::FsProvider;
use greybel_transpiler::Transpiler;

use crate::support::greyscript::{build_modes, create_fixtures};
use crate::support::without_obfuscation;

#[test]
fn should_transpile_every_script_in_every_mode() {
    insta::glob!("fixtures/greyscript/scripts/*.src", |path| {
        let source = std::fs::read_to_string(path).expect("script");
        let modes = build_modes();

        let out = create_fixtures().render_sections(modes, |options| {
            Transpiler::new(&options).transpile(&source)
        });

        insta::assert_snapshot!(out);
    });
}

#[test]
fn should_bundle_every_script_in_every_mode() {
    insta::glob!("fixtures/greyscript/{scripts,special}/*.src", |path| {
        let entry = FsProvider::create_uri(path);
        let modes = build_modes()
            .into_iter()
            .take(3)
            .map(|(title, options)| (title, without_obfuscation(options)));

        let out = create_fixtures().render_sections(modes, |options| {
            Transpiler::new(&options)
                .transpile_project(&entry, &FsProvider::default())
                .map(|outputs| create_fixtures().format_outputs(&outputs))
        });

        insta::assert_snapshot!(out);
    });
}
