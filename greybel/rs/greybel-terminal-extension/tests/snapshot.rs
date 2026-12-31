use greybel_terminal_extension::CommandBatch;

use crate::support::SnapshotFixture;

#[test]
fn should_run_the_shared_snapshot_cases() {
    for fixture in SnapshotFixture::read_all() {
        assert_eq!(
            fixture.run(),
            fixture.reference_results(),
            "{}",
            fixture.name
        );
    }
}

#[test]
fn should_find_the_request_line_of_a_prompt() {
    let line = "\u{1b}]gb;0,0,1|1,4|\u{7}";
    let prompt = CommandBatch::write_prompt(line, "Press any key to continue");

    assert_eq!(
        prompt,
        format!("<size=0>{line}</size>Press any key to continue")
    );
    assert_eq!(CommandBatch::find_prompt_line(&prompt), Some(line));
    assert_eq!(CommandBatch::find_prompt_line("Name? "), None);
    assert_eq!(CommandBatch::find_prompt_line("\u{1b}]gb;0,0,1|1,4|"), None);
}
