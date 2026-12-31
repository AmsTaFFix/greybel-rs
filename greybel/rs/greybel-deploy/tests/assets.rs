use greybel_deploy::{DeployReport, DeploySession};

use crate::support::deploy::create_bundle;

#[test]
fn should_hash_content_as_grey_hacks_md5() {
    assert_eq!(
        (DeploySession::hash("#..#"), DeploySession::hash("")),
        (
            "26171ea8687f759fcb11e6f1dfa99524".to_owned(),
            "d41d8cd98f00b204e9800998ecf8427e".to_owned()
        )
    );
}

#[test]
fn should_summarize_the_assets_of_a_deploy_report() {
    let bundle = create_bundle(&[("pal.txt", "ff0000")]);
    let report = DeployReport {
        write_count: 1,
        match_count: 22,
        deletions: vec!["old.txt".to_owned()],
        programs: Vec::new(),
    };

    assert_eq!(
        report.summarize_assets(&bundle),
        "Assets: 1 written, 22 unchanged, 1 deleted. They are in /root/assets/: pal.txt is /root/assets/pal.txt."
    );
}
