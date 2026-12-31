#[path = "support/mission_drafts.rs"]
pub(crate) mod support;

use support::{build_assignment, build_draft, build_npc};

use super::replaced_account;

#[test]
fn should_pick_the_account_the_mission_npc_replaces() {
    let computer_draft = build_draft(&["Aaa", "Bbb", "Ccc"]);

    assert_eq!(
        replaced_account(
            &computer_draft,
            &build_npc("Bbb"),
            &build_assignment(Some(0.0))
        ),
        Some("Bbb".to_owned())
    );
    assert_eq!(
        replaced_account(
            &computer_draft,
            &build_npc("Zzz"),
            &build_assignment(Some(0.0))
        ),
        Some("Aaa".to_owned())
    );
    assert_eq!(
        replaced_account(
            &computer_draft,
            &build_npc("Zzz"),
            &build_assignment(Some(0.5))
        ),
        Some("Bbb".to_owned())
    );
    assert_eq!(
        replaced_account(
            &computer_draft,
            &build_npc("Zzz"),
            &build_assignment(Some(0.999))
        ),
        Some("Ccc".to_owned())
    );
    assert_eq!(
        replaced_account(
            &build_draft(&[]),
            &build_npc("Zzz"),
            &build_assignment(Some(0.5))
        ),
        None
    );
}
