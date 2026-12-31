use text_mesh_test_support::reference::assert_known;

use crate::support::{KNOWN_DIFFERENCES, compare, lay_out, read_captures};

#[test]
fn should_lay_out_every_case_like_text_mesh_pro() {
    let captures = read_captures();

    let differences = captures.differences(|differences, case, width| {
        compare(differences, &case.items, &lay_out(&case.source, width));
    });

    assert_known(&differences, KNOWN_DIFFERENCES);
}
