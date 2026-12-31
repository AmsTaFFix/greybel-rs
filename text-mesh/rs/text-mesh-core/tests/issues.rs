use text_mesh_core::{TagIssue, TagIssueKind};

use crate::support::inspect_issues;

#[test]
fn should_report_literal_tags() {
    let text = "<foo>a<Color=red>b<color=#zz>c<b>d</b>";

    let issues = inspect_issues(text);

    assert_eq!(
        issues,
        [
            TagIssue {
                tag: "<foo>".to_owned(),
                kind: TagIssueKind::Literal,
            },
            TagIssue {
                tag: "<Color=red>".to_owned(),
                kind: TagIssueKind::Literal,
            },
            TagIssue {
                tag: "<color=#zz>".to_owned(),
                kind: TagIssueKind::Literal,
            },
        ]
    );
}

#[test]
fn should_report_a_size_above_the_cap() {
    let text = "<size=80>big</size><size=40>fine";

    let issues = inspect_issues(text);

    assert_eq!(
        issues,
        [TagIssue {
            tag: "<size=80>".to_owned(),
            kind: TagIssueKind::SizeOverCap {
                size: 80.0,
                cap: 60.0,
            },
        }]
    );
}

#[test]
fn should_not_report_tags_inside_noparse() {
    let text = "<noparse><foo></noparse>";

    let issues = inspect_issues(text);

    assert_eq!(issues, []);
}
