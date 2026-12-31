use support::setup::collect_font_names;

use crate::support;

#[test]
fn should_export_every_font_of_the_setup() {
    let setup = text_mesh_test_support::setup();

    let names = collect_font_names(&setup.fonts);

    assert_eq!(
        names,
        [
            "FiraMono-Regular SDF",
            "Sarabun-Regular SDF",
            "LiberationSans SDF"
        ]
    );
}

#[test]
fn should_export_every_fonts_atlases() {
    let setup = text_mesh_test_support::setup();

    let missing_files: Vec<String> = setup
        .fonts
        .fonts
        .iter()
        .flat_map(|font| {
            let count = font.atlas.map_or(0, |atlas| atlas.count);

            (0..count).map(move |index| format!("{}.{index}.png", font.name))
        })
        .filter(|file| {
            !text_mesh_test_support::folder()
                .join("atlases")
                .join(file)
                .exists()
        })
        .collect();

    assert!(missing_files.is_empty(), "{missing_files:?}");
}

#[test]
fn should_make_the_terminals_font_primary() {
    let setup = text_mesh_test_support::setup();

    let primary = &setup.fonts.fonts[setup.fonts.primary].name;

    assert_eq!(primary, "FiraMono-Regular SDF");
}
