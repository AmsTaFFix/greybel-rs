use asset_bundle::{Bundle, Fingerprint};
use greyhack_text_mesh_assets::{AtlasFile, FontFile, TERMINAL_TEXT};
use text_mesh_setup::Setup;

#[test]
fn should_hold_the_files_its_fingerprint_lists() {
    let fingerprint_json = include_str!("../fingerprint.json");
    let fingerprint =
        Fingerprint::read(fingerprint_json).expect("fingerprint.json is a fingerprint");
    let bundle =
        Bundle::read(include_bytes!("../assets.bundle")).expect("assets.bundle is a bundle");

    let actual = bundle.compute_fingerprint(&fingerprint.game);

    assert_eq!(
        actual.to_json(),
        fingerprint_json,
        "run `make assets` in greybel/dotnet"
    );
}

#[test]
fn should_hold_every_atlas_of_every_font_at_its_size() {
    let fonts = &TERMINAL_TEXT.font_set.fonts;

    let size_mismatches: Vec<String> = fonts
        .iter()
        .flat_map(|font| {
            let atlas = font.atlas.expect("the game's fonts have atlases");

            (0..atlas.count).filter_map(move |index| {
                let size = AtlasFile::find(&font.name, index).map(|file| file.alpha.len());
                let expected = usize::from(atlas.width) * usize::from(atlas.height);

                (size != Some(expected)).then(|| format!("{} atlas {index}: {size:?}", font.name))
            })
        })
        .collect();

    assert!(size_mismatches.is_empty(), "{size_mismatches:?}");
}

#[test]
fn should_resolve_fullwidth_forms_from_the_first_cjk_fallback() {
    let fonts = &TERMINAL_TEXT.font_set;
    let global_names: Vec<&str> = fonts
        .global_fallbacks
        .iter()
        .map(|&index| fonts.fonts[index].name.as_ref())
        .collect();

    assert_eq!(
        global_names,
        [
            "JetBrainsMono-Regular SDF_RUUK",
            "NotoSansMonoCJKsc-Regular SDF_ZH_01",
            "Mplus1Code-Regular SDF_JP",
            "Taviraj-Medium SDF",
            "GreyHackNull SDF",
        ]
    );

    let cjk = fonts
        .find("NotoSansMonoCJKsc-Regular SDF_ZH_01")
        .expect("the first CJK atlas is bundled");
    let font = fonts.font(cjk);
    let atlas = font.atlas.expect("the CJK font has an atlas");

    assert_eq!(
        (
            font.face.point_size,
            atlas.padding,
            atlas.render_mode.unity()
        ),
        (36.0, 4, 4165)
    );
    assert!(font.fallbacks.is_empty());
    for character in ['Ａ', '\u{3000}', '一'] {
        assert_eq!(
            fonts.glyph(fonts.primary, character).map(|font| font.0),
            Some(cjk)
        );
    }
}

#[test]
fn should_hold_the_sprite_sheet_at_its_texture_size() {
    let sheet = TERMINAL_TEXT.sprite_sheet;

    let size = sheet.rgba.len();

    assert_eq!(
        size,
        usize::from(sheet.width) * usize::from(sheet.height) * 4
    );
}

#[test]
fn should_place_every_glyph_inside_its_atlas() {
    let fonts = &TERMINAL_TEXT.font_set.fonts;

    let misplaced_glyphs: Vec<String> = fonts
        .iter()
        .flat_map(|font| {
            let atlas = font.atlas.expect("the game's fonts have atlases");

            font.glyphs.iter().filter_map(move |glyph| {
                let rect = glyph.rect;
                let inside = rect.atlas < atlas.count
                    && rect.x + rect.width <= atlas.width
                    && rect.y + rect.height <= atlas.height;

                (!inside).then(|| format!("{} {:?}: {rect:?}", font.name, glyph.character))
            })
        })
        .collect();

    assert!(misplaced_glyphs.is_empty(), "{misplaced_glyphs:?}");
}

#[test]
fn should_keep_the_glyph_and_kerning_tables_sorted() {
    let fonts = &TERMINAL_TEXT.font_set.fonts;

    let unsorted_fonts: Vec<&str> = fonts
        .iter()
        .filter(|font| !font.is_sorted())
        .map(|font| font.name.as_ref())
        .collect();

    assert!(unsorted_fonts.is_empty(), "{unsorted_fonts:?}");
}

#[test]
fn should_have_a_font_file_for_every_font_asset_made_from_one() {
    let bundle =
        Bundle::read(include_bytes!("../assets.bundle")).expect("assets.bundle is a bundle");
    let setup = Setup::read(
        bundle
            .text("text-mesh.json")
            .expect("the bundle has text-mesh.json"),
    )
    .expect("text-mesh.json is the game's setup");

    let sources = setup.font_sources();
    let missing_fonts: Vec<&str> = sources
        .iter()
        .map(|&(name, _)| name)
        .filter(|name| FontFile::find(name).is_none())
        .collect();

    assert!(!sources.is_empty());
    assert!(missing_fonts.is_empty(), "{missing_fonts:?}");
}

#[test]
fn should_read_the_games_terminal_settings() {
    let terminal = &*TERMINAL_TEXT;

    let terminal_settings = (
        terminal.settings.font_size,
        terminal.settings.line_spacing,
        terminal.frame.padding,
        terminal.frame.item_min_height,
    );

    assert_eq!(terminal_settings, (16.5, 4.5, 10.0, 24.0));
}
