use greyhack_script_window::{BitmapFontSpec, TextEngine, WindowFontSpec};
use text_mesh_font::RenderMode;

/// The window's fonts are baked from Rubik 2.300's static Regular, as the game embeds it, with the game's creation
/// settings (sampling point size, padding, render mode and atlas size): each glyph's atlas rectangle has the size of
/// the game's, but for a few a pixel wider or narrower, where the game's packer rounded the outline's box the other way.
#[test]
fn should_bake_the_glyphs_at_the_games_rectangle_sizes() {
    let off_by_one: Vec<String> = WindowFontSpec::all()
        .iter()
        .filter(|spec| spec.name.starts_with("Rubik"))
        .flat_map(|spec| {
            let fonts = TextEngine::new().font_set(&spec.name);
            let font = fonts.font(fonts.primary).clone();

            spec.rects
                .iter()
                .filter_map(move |&(character, [_, _, width, height, _])| {
                    let glyph = font
                        .glyphs
                        .iter()
                        .find(|glyph| glyph.character == character)?;
                    let size = (i32::from(glyph.rect.width), i32::from(glyph.rect.height));

                    (width > 0 && size != (width, height)).then(|| {
                        format!(
                            "{} {character}: {size:?} for {:?}",
                            spec.name,
                            (width, height)
                        )
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect();

    assert_eq!(
        off_by_one,
        [
            "Rubik-Regular SDF \": (46, 38) for (45, 38)",
            "Rubik-Regular SDF %: (114, 122) for (113, 122)",
            "Rubik-Regular SDF ?: (80, 120) for (79, 120)",
            "Rubik-Regular SDF C: (96, 122) for (95, 122)",
            "Rubik-Regular SDF O: (96, 122) for (95, 122)",
            "Rubik-Regular SDF Q: (96, 131) for (95, 131)",
            "Rubik-Regular SDF s: (73, 92) for (74, 92)",
            "Rubik-Regular-TR SDF \u{c7}: (83, 138) for (84, 138)",
        ]
    );
}

#[test]
fn should_give_rubik_its_line_height() {
    let height = TextEngine::new().line_height("Rubik-Regular SDF", 16.0);

    assert!((height - 18.96).abs() < 0.01, "{height}");
}

/// The title's legacy `Text` draws with Rubik as a dynamic font: FreeType's unhinted coverage bitmaps (`Smooth`) at
/// 16 pixels, with the font's line metrics and the characters of its TextMesh Pro assets.
#[test]
fn should_bake_the_titles_font_as_bitmaps() {
    let fonts = BitmapFontSpec::all();
    let rubik = fonts.first().expect("a legacy font");

    assert_eq!(fonts.len(), 1);
    assert_eq!(
        (
            rubik.name.as_str(),
            rubik.font_size,
            rubik.padding,
            rubik.render_mode
        ),
        ("Rubik-Regular", 16, 1, RenderMode::Smooth)
    );
    assert!((rubik.line_spacing - 18.96).abs() < 0.01 && (rubik.ascent - 14.96).abs() < 0.01);
    assert!(rubik.characters.contains(&'A') && rubik.characters.contains(&'\u{11f}'));
}
