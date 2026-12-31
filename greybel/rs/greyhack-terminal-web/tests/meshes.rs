use text_mesh_test_support::reference::assert_known;

use crate::support::meshes::{KNOWN_DIFFERENCES, create_reference};

#[test]
fn should_build_the_meshes_text_mesh_pro_builds_for_every_case() {
    let reference = create_reference();
    let captures = reference.captures();

    let differences = reference.differences(&captures);

    assert_known(&differences, KNOWN_DIFFERENCES);
}

#[test]
fn should_capture_over_the_games_assets() {
    let reference = create_reference();
    let recorded_fingerprints = reference.recorded_asset_fingerprints();

    let fingerprints = reference.asset_fingerprints(recorded_fingerprints.keys());

    assert_eq!(
        fingerprints, recorded_fingerprints,
        "the meshes were captured over other font or sprite assets than the game's: refresh them with REFRESH_REFERENCE=1"
    );
}
