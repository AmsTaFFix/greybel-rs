use greyhack_script_window::WindowSetup;

/// A sliced sprite's trimmed margins come from its fractional texture rectangle: the UI sprites fill their 32-texel
/// textures but for a few hundredths of a texel, which an integer rectangle rounded to one texel on the right and top.
#[test]
fn should_trim_the_fractional_texture_rectangle() {
    let input = &WindowSetup::game().sprites["InputFieldBackground"];
    let padding = input.padding();

    assert_eq!(input.size, [32, 32]);
    assert!(padding.iter().all(|&side| side < 0.06), "{padding:?}");
    assert!((input.texture_origin()[0] - 0.0268).abs() < 0.001);
}

/// The game's default quality level forces anisotropic filtering on, so a texture imported without it samples with
/// Unity's forced minimum of 9 taps; the UI sprites' own 16 stay.
#[test]
fn should_force_anisotropic_filtering_at_the_default_quality() {
    let setup = WindowSetup::game();
    let button = setup.sprites["uDialog_kOS_Button"]
        .texture
        .expect("the button's texture");
    let input = setup.sprites["InputFieldBackground"]
        .texture
        .expect("the input field's texture");

    assert_eq!((button.anisotropy, button.mip_count), (1, 1));
    assert_eq!((input.anisotropy, input.mip_count), (16, 6));
    assert_eq!(setup.quality.anisotropy(button.anisotropy), 9);
    assert_eq!(setup.quality.anisotropy(input.anisotropy), 16);
}
